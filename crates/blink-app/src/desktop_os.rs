//! Native desktop OS integration helpers (notifications and launch-at-login).
//!
//! - **macOS**: uses `UNUserNotificationCenter` + `UNUserNotificationCenterDelegate` inside an
//!   `.app` bundle (with `CFBundleIdentifier`), embedding `conv_id` in `userInfo` and grouping by
//!   `threadIdentifier`. Falls back to `osascript` only when executed as a bare binary (e.g.
//!   `cargo run`), where `UNUserNotificationCenter.currentNotificationCenter` throws an exception.
//! - **Windows**: sets explicit AUMID `dev.blinkim.windows`, registers per-user metadata under
//!   `HKCU\Software\Classes\AppUserModelId\dev.blinkim.windows`, and delivers in-process WinRT
//!   `ToastGeneric` notifications on a persistent MTA worker thread with `Activated` / `Dismissed`
//!   / `Failed` handlers so clicking a toast focuses BlinkIM and opens the target conversation.
//! - **Linux / other Unix**: uses `notify-send`.

use blink_core::ConversationId;
use std::sync::{Mutex, OnceLock};

#[cfg(any(target_os = "macos", target_os = "windows"))]
use std::sync::atomic::AtomicU64;

#[cfg(any(target_os = "macos", target_os = "windows"))]
static NOTIF_SEQ: AtomicU64 = AtomicU64::new(1);

static NOTIF_WAKER: OnceLock<Mutex<Option<cpui::Waker>>> = OnceLock::new();
static PENDING_OPEN_CONV: OnceLock<Mutex<Option<ConversationId>>> = OnceLock::new();

fn waker_slot() -> &'static Mutex<Option<cpui::Waker>> {
    NOTIF_WAKER.get_or_init(|| Mutex::new(None))
}

fn pending_conv_slot() -> &'static Mutex<Option<ConversationId>> {
    PENDING_OPEN_CONV.get_or_init(|| Mutex::new(None))
}

/// Initializes native desktop notifications as early as possible on app startup (before the UI
/// event loop starts and before the main window is created).
#[allow(unused_variables)]
pub(crate) fn init_notifications(request_permission: bool) {
    #[cfg(target_os = "macos")]
    macos::init(request_permission);

    #[cfg(target_os = "windows")]
    windows_notif::init();
}

/// Requests OS notification authorization when the user enables notifications.
pub(crate) fn request_notification_permission() {
    #[cfg(target_os = "macos")]
    macos::request_permission();
}

/// Registers the `cpui::Waker` used to wake the UI event loop when a notification is clicked.
pub(crate) fn register_notification_waker(waker: cpui::Waker) {
    if let Ok(mut guard) = waker_slot().lock() {
        *guard = Some(waker);
    }
    // If a notification click arrived before the waker was registered (e.g. cold launch), wake now.
    let has_pending = pending_conv_slot()
        .lock()
        .map(|g| g.is_some())
        .unwrap_or(false);
    if has_pending {
        wake_ui();
    }
}

/// Returns and clears the latest conversation requested by clicking an OS notification.
pub(crate) fn take_pending_open_conversation() -> Option<ConversationId> {
    pending_conv_slot().lock().ok()?.take()
}

fn wake_ui() {
    let waker = waker_slot().lock().ok().and_then(|g| g.clone());
    if let Some(waker) = waker {
        waker.wake();
    }
}

fn enqueue_open_conversation(conv_id: ConversationId) {
    if let Ok(mut guard) = pending_conv_slot().lock() {
        *guard = Some(conv_id);
    }
    wake_ui();
}

/// Brings the desktop application to the foreground (called from the UI thread on click).
pub(crate) fn activate_app() {
    #[cfg(target_os = "macos")]
    macos::activate_app();

    #[cfg(target_os = "windows")]
    windows_notif::activate_app();
}

#[allow(unused_variables)]
pub(crate) fn send_os_notification(conv_id: ConversationId, title: &str, body: &str) {
    let title = sanitize_line(title, 80);
    let body = sanitize_line(body, 180);
    if title.is_empty() && body.is_empty() {
        return;
    }

    #[cfg(target_os = "macos")]
    macos::send(conv_id, title, body);

    #[cfg(target_os = "windows")]
    windows_notif::send(conv_id, title, body);

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::thread::Builder::new()
            .name("blink-os-notify".into())
            .spawn(move || {
                let _ = std::process::Command::new("notify-send")
                    .arg("--app-name=BlinkIM")
                    .arg("--")
                    .arg(&title)
                    .arg(&body)
                    .status();
            })
            .ok();
    }
}

/// Dismisses delivered notifications belonging to `conv_id` once the user opens or reads it.
#[allow(unused_variables)]
pub(crate) fn clear_conversation_notifications(conv_id: ConversationId) {
    #[cfg(target_os = "macos")]
    macos::clear_conversation(conv_id);

    #[cfg(target_os = "windows")]
    windows_notif::clear_conversation(conv_id);
}

#[cfg(target_os = "macos")]
mod macos {
    use super::{
        decode_conv_id, encode_conv_id, enqueue_open_conversation, NOTIF_SEQ,
    };
    use blink_core::ConversationId;
    use block2::{Block, RcBlock};
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject};
    use objc2::{class, declare_class, msg_send, msg_send_id, mutability, sel, ClassType, DeclaredClass};
    use objc2_foundation::{NSArray, NSBundle, NSDictionary, NSError, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNMutableNotificationContent, UNNotification,
        UNNotificationDismissActionIdentifier, UNNotificationPresentationOptions,
        UNNotificationRequest, UNNotificationResponse, UNNotificationSound,
        UNUserNotificationCenter, UNUserNotificationCenterDelegate,
    };
    use std::ptr::NonNull;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::OnceLock;

    const CONV_ID_KEY: &str = "conv_id";

    static AUTH_REQUESTED: AtomicBool = AtomicBool::new(false);
    static DELEGATE: OnceLock<Retained<BlinkNotificationDelegate>> = OnceLock::new();

    declare_class!(
        struct BlinkNotificationDelegate;

        unsafe impl ClassType for BlinkNotificationDelegate {
            type Super = NSObject;
            type Mutability = mutability::InteriorMutable;
            const NAME: &'static str = "BlinkIMNotificationDelegate";
        }

        impl DeclaredClass for BlinkNotificationDelegate {
            type Ivars = ();
        }

        unsafe impl NSObjectProtocol for BlinkNotificationDelegate {}

        unsafe impl UNUserNotificationCenterDelegate for BlinkNotificationDelegate {
            #[method(userNotificationCenter:willPresentNotification:withCompletionHandler:)]
            unsafe fn will_present_notification(
                &self,
                _center: &UNUserNotificationCenter,
                _notification: &UNNotification,
                completion_handler: &Block<dyn Fn(UNNotificationPresentationOptions)>,
            ) {
                // `BlinkApp` already suppresses notifications for the currently focused active chat.
                let opts = UNNotificationPresentationOptions::UNNotificationPresentationOptionBanner
                    | UNNotificationPresentationOptions::UNNotificationPresentationOptionList
                    | UNNotificationPresentationOptions::UNNotificationPresentationOptionSound;
                completion_handler.call((opts,));
            }

            #[method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:)]
            unsafe fn did_receive_notification_response(
                &self,
                _center: &UNUserNotificationCenter,
                response: &UNNotificationResponse,
                completion_handler: &Block<dyn Fn()>,
            ) {
                let action = response.actionIdentifier();
                if !action.isEqualToString(UNNotificationDismissActionIdentifier) {
                    let user_info = response.notification().request().content().userInfo();
                    let key = NSString::from_str(CONV_ID_KEY);
                    if let Some(obj) = user_info.objectForKey(&key) {
                        let is_str: Bool = msg_send![&obj, isKindOfClass: NSString::class()];
                        if is_str.as_bool() {
                            let val: &NSString = &*(Retained::as_ptr(&obj) as *const NSString);
                            if let Some(conv_id) = decode_conv_id(&val.to_string()) {
                                enqueue_open_conversation(conv_id);
                            }
                        }
                    }
                }
                completion_handler.call(());
            }
        }
    );

    // SAFETY: `BlinkNotificationDelegate` carries no ivars and all delegate handlers synchronize
    // through the global `Mutex`es in the parent module.
    unsafe impl Send for BlinkNotificationDelegate {}
    unsafe impl Sync for BlinkNotificationDelegate {}

    impl BlinkNotificationDelegate {
        fn new() -> Retained<Self> {
            let this = Self::alloc().set_ivars(());
            unsafe { msg_send_id![super(this), init] }
        }
    }

    fn is_app_bundle() -> bool {
        unsafe { NSBundle::mainBundle().bundleIdentifier().is_some() }
    }

    fn ensure_delegate() -> bool {
        if !is_app_bundle() {
            return false;
        }
        let delegate = DELEGATE.get_or_init(BlinkNotificationDelegate::new);
        unsafe {
            let center = UNUserNotificationCenter::currentNotificationCenter();
            let proto = ProtocolObject::from_ref(&**delegate);
            center.setDelegate(Some(proto));
        }
        true
    }

    pub(super) fn init(request_perm: bool) {
        if ensure_delegate() && request_perm {
            request_permission();
        }
    }

    pub(super) fn request_permission() {
        if !ensure_delegate() {
            return;
        }
        if AUTH_REQUESTED.swap(true, Ordering::SeqCst) {
            return;
        }
        let options = UNAuthorizationOptions::UNAuthorizationOptionAlert
            | UNAuthorizationOptions::UNAuthorizationOptionSound
            | UNAuthorizationOptions::UNAuthorizationOptionBadge;
        let handler = RcBlock::new(|granted: Bool, err: *mut NSError| {
            if !err.is_null() {
                let desc = unsafe { (&*err).localizedDescription().to_string() };
                tracing::warn!(error = %desc, "macOS notification authorization failed");
            } else if !granted.as_bool() {
                tracing::debug!("macOS notification authorization was not granted");
            }
        });
        unsafe {
            let center = UNUserNotificationCenter::currentNotificationCenter();
            center.requestAuthorizationWithOptions_completionHandler(options, &handler);
        }
    }

    pub(super) fn send(conv_id: ConversationId, title: String, body: String) {
        if !is_app_bundle() {
            send_osascript_fallback(title, body);
            return;
        }
        ensure_delegate();
        request_permission();

        let conv_hex = encode_conv_id(conv_id);
        let seq = NOTIF_SEQ.fetch_add(1, Ordering::Relaxed);
        let req_id = format!("blinkim-{conv_hex}-{seq}");

        unsafe {
            let content = UNMutableNotificationContent::new();
            content.setTitle(&NSString::from_str(&title));
            content.setBody(&NSString::from_str(&body));
            content.setSound(Some(&UNNotificationSound::defaultSound()));
            content.setThreadIdentifier(&NSString::from_str(&conv_hex));

            let key = NSString::from_str(CONV_ID_KEY);
            let val = NSString::from_str(&conv_hex);
            let dict: Retained<NSDictionary<NSString, NSString>> =
                NSDictionary::from_vec(&[&*key], vec![val]);
            let raw_dict: &NSDictionary = &*(Retained::as_ptr(&dict) as *const NSDictionary);
            content.setUserInfo(raw_dict);

            let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
                &NSString::from_str(&req_id),
                &content,
                None,
            );
            let handler = RcBlock::new(|err: *mut NSError| {
                if !err.is_null() {
                    let desc = (&*err).localizedDescription().to_string();
                    tracing::warn!(error = %desc, "failed to deliver macOS notification");
                }
            });
            let center = UNUserNotificationCenter::currentNotificationCenter();
            center.addNotificationRequest_withCompletionHandler(&request, Some(&handler));
        }
    }

    pub(super) fn clear_conversation(conv_id: ConversationId) {
        if !is_app_bundle() {
            return;
        }
        let target_thread = encode_conv_id(conv_id);
        let handler = RcBlock::new(move |delivered: NonNull<NSArray<UNNotification>>| unsafe {
            let list = delivered.as_ref();
            let mut ids: Vec<Retained<NSString>> = Vec::new();
            for notif in list.iter() {
                let req = notif.request();
                if req.content().threadIdentifier().to_string() == target_thread {
                    ids.push(req.identifier());
                }
            }
            if !ids.is_empty() {
                let arr = NSArray::from_vec(ids);
                UNUserNotificationCenter::currentNotificationCenter()
                    .removeDeliveredNotificationsWithIdentifiers(&arr);
            }
        });
        unsafe {
            UNUserNotificationCenter::currentNotificationCenter()
                .getDeliveredNotificationsWithCompletionHandler(&handler);
        }
    }

    pub(super) fn activate_app() {
        unsafe {
            let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            if app.is_null() {
                return;
            }
            let has_activate: Bool = msg_send![app, respondsToSelector: sel!(activate)];
            if has_activate.as_bool() {
                let _: () = msg_send![app, activate];
            } else {
                let _: () = msg_send![app, activateIgnoringOtherApps: Bool::YES];
            }
        }
    }

    fn send_osascript_fallback(title: String, body: String) {
        std::thread::Builder::new()
            .name("blink-os-notify".into())
            .spawn(move || {
                let _ = std::process::Command::new("osascript")
                    .arg("-e")
                    .arg("on run {notifBody, notifTitle}")
                    .arg("-e")
                    .arg("display notification notifBody with title notifTitle")
                    .arg("-e")
                    .arg("end run")
                    .arg("--")
                    .arg(&body)
                    .arg(&title)
                    .status();
            })
            .ok();
    }
}

#[cfg(target_os = "windows")]
mod windows_notif {
    use super::{
        build_windows_toast_xml, enqueue_open_conversation, parse_toast_launch, toast_group_id,
        toast_tag_id, NOTIF_SEQ,
    };
    use blink_core::ConversationId;
    use std::collections::VecDeque;
    use std::ffi::c_void;
    use std::sync::atomic::Ordering;
    use std::sync::{mpsc, Mutex, OnceLock};
    use windows::core::{IInspectable, Interface, Ref, HSTRING, PCWSTR};
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::Foundation::TypedEventHandler;
    use windows::UI::Notifications::{
        ToastActivatedEventArgs, ToastDismissedEventArgs, ToastFailedEventArgs, ToastNotification,
        ToastNotificationManager,
    };
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;

    pub(super) const WINDOWS_AUMID: &str = "dev.blinkim.windows";
    const AUMID_REG_SUBKEY: &str = r"Software\Classes\AppUserModelId\dev.blinkim.windows";
    const MAX_ACTIVE_TOASTS: usize = 64;

    enum WinCmd {
        Send {
            seq: u64,
            conv_id: ConversationId,
            title: String,
            body: String,
        },
        ClearGroup(String),
    }

    static WORKER_TX: OnceLock<Mutex<mpsc::Sender<WinCmd>>> = OnceLock::new();
    static ACTIVE_TOASTS: OnceLock<Mutex<VecDeque<(u64, String, ToastNotification)>>> =
        OnceLock::new();
    static PROCESS_INIT: OnceLock<()> = OnceLock::new();

    fn active_toasts() -> &'static Mutex<VecDeque<(u64, String, ToastNotification)>> {
        ACTIVE_TOASTS.get_or_init(|| Mutex::new(VecDeque::new()))
    }

    fn remove_active_toast(seq: u64) {
        if let Ok(mut list) = active_toasts().lock() {
            list.retain(|(id, _, _)| *id != seq);
        }
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn set_reg_sz(subkey: &str, name: &str, value: &str) {
        let subkey_w = to_wide_null(subkey);
        let name_w = to_wide_null(name);
        let value_w = to_wide_null(value);
        let byte_len = (value_w.len() * std::mem::size_of::<u16>()) as u32;
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                PCWSTR::from_raw(subkey_w.as_ptr()),
                PCWSTR::from_raw(name_w.as_ptr()),
                REG_SZ.0,
                Some(value_w.as_ptr() as *const c_void),
                byte_len,
            )
        };
        if status != ERROR_SUCCESS {
            tracing::warn!(name, code = status.0, "failed to write Windows AUMID registry value");
        }
    }

    fn register_aumid() {
        set_reg_sz(AUMID_REG_SUBKEY, "DisplayName", "BlinkIM");
        if let Some(icon_path) = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|dir| dir.join("BlinkIM.ico")))
            .filter(|p| p.is_file())
        {
            if let Some(icon_str) = icon_path.to_str() {
                set_reg_sz(AUMID_REG_SUBKEY, "IconUri", icon_str);
            }
        }
    }

    fn ensure_worker() -> &'static Mutex<mpsc::Sender<WinCmd>> {
        PROCESS_INIT.get_or_init(|| {
            let aumid_w = to_wide_null(WINDOWS_AUMID);
            if let Err(err) = unsafe {
                SetCurrentProcessExplicitAppUserModelID(PCWSTR::from_raw(aumid_w.as_ptr()))
            } {
                tracing::warn!(error = %err, "SetCurrentProcessExplicitAppUserModelID failed");
            }
            register_aumid();
        });
        WORKER_TX.get_or_init(|| {
            let (tx, rx) = mpsc::channel::<WinCmd>();
            let _ = std::thread::Builder::new()
                .name("blink-win-notify".into())
                .spawn(move || {
                    // Keep the WinRT MTA initialized for the entire process lifetime so active
                    // toast `Activated` delegates remain valid until clicked or dismissed.
                    let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
                    while let Ok(cmd) = rx.recv() {
                        match cmd {
                            WinCmd::Send {
                                seq,
                                conv_id,
                                title,
                                body,
                            } => {
                                if let Err(err) = show_toast(seq, conv_id, &title, &body) {
                                    remove_active_toast(seq);
                                    tracing::warn!(error = %err, "failed to show Windows toast notification");
                                }
                            }
                            WinCmd::ClearGroup(group) => clear_group(&group),
                        }
                    }
                });
            Mutex::new(tx)
        })
    }

    fn show_toast(
        seq: u64,
        conv_id: ConversationId,
        title: &str,
        body: &str,
    ) -> windows::core::Result<()> {
        let xml_str = build_windows_toast_xml(conv_id, title, body);
        let xml = XmlDocument::new()?;
        xml.LoadXml(&HSTRING::from(&xml_str))?;

        let toast = ToastNotification::CreateToastNotification(&xml)?;
        let group = toast_group_id(conv_id);
        let tag = toast_tag_id(seq);
        let _ = toast.SetGroup(&HSTRING::from(&group));
        let _ = toast.SetTag(&HSTRING::from(&tag));

        let on_activated = TypedEventHandler::<ToastNotification, IInspectable>::new(
            move |_sender: Ref<'_, ToastNotification>, args: Ref<'_, IInspectable>| {
                let target = args
                    .as_ref()
                    .and_then(|a| a.cast::<ToastActivatedEventArgs>().ok())
                    .and_then(|e| e.Arguments().ok())
                    .and_then(|s| parse_toast_launch(&s.to_string()))
                    .unwrap_or(conv_id);
                remove_active_toast(seq);
                activate_app();
                enqueue_open_conversation(target);
                Ok(())
            },
        );
        let on_dismissed = TypedEventHandler::<ToastNotification, ToastDismissedEventArgs>::new(
            move |_sender: Ref<'_, ToastNotification>, _args: Ref<'_, ToastDismissedEventArgs>| {
                remove_active_toast(seq);
                Ok(())
            },
        );
        let on_failed = TypedEventHandler::<ToastNotification, ToastFailedEventArgs>::new(
            move |_sender: Ref<'_, ToastNotification>, args: Ref<'_, ToastFailedEventArgs>| {
                if let Some(code) = args.as_ref().and_then(|a| a.ErrorCode().ok()) {
                    tracing::warn!(code = ?code, "Windows toast delivery failed");
                }
                remove_active_toast(seq);
                Ok(())
            },
        );

        toast.Activated(&on_activated)?;
        let _ = toast.Dismissed(&on_dismissed);
        let _ = toast.Failed(&on_failed);

        if let Ok(mut list) = active_toasts().lock() {
            while list.len() >= MAX_ACTIVE_TOASTS {
                list.pop_front();
            }
            list.push_back((seq, group, toast.clone()));
        }

        let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(
            WINDOWS_AUMID,
        ))?;
        notifier.Show(&toast)?;
        Ok(())
    }

    fn clear_group(group: &str) {
        if let Ok(mut list) = active_toasts().lock() {
            list.retain(|(_, g, _)| g != group);
        }
        if let Ok(history) = ToastNotificationManager::History() {
            let _ = history.RemoveGroupWithId(
                &HSTRING::from(group),
                &HSTRING::from(WINDOWS_AUMID),
            );
        }
    }

    pub(super) fn init() {
        let _ = ensure_worker();
    }

    pub(super) fn send(conv_id: ConversationId, title: String, body: String) {
        let seq = NOTIF_SEQ.fetch_add(1, Ordering::Relaxed);
        if let Ok(tx) = ensure_worker().lock() {
            let _ = tx.send(WinCmd::Send {
                seq,
                conv_id,
                title,
                body,
            });
        }
    }

    pub(super) fn clear_conversation(conv_id: ConversationId) {
        let Some(tx) = WORKER_TX.get() else {
            return;
        };
        if let Ok(tx) = tx.lock() {
            let _ = tx.send(WinCmd::ClearGroup(toast_group_id(conv_id)));
        }
    }

    pub(super) fn activate_app() {
        unsafe {
            let _ = AllowSetForegroundWindow(GetCurrentProcessId());
        }
    }
}

pub(crate) fn set_launch_at_login(enabled: bool) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME").ok_or_else(|| "HOME is not set".to_string())?;
        let agents_dir = std::path::PathBuf::from(home).join("Library/LaunchAgents");
        let plist_path = agents_dir.join("dev.blinkim.BlinkIM.plist");
        if !enabled {
            if plist_path.exists() {
                std::fs::remove_file(&plist_path).map_err(|e| e.to_string())?;
            }
            return Ok(());
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe_str = exe.to_string_lossy();
        let plist = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
             <plist version=\"1.0\">\n\
             <dict>\n\
               <key>Label</key>\n\
               <string>dev.blinkim.BlinkIM</string>\n\
               <key>ProgramArguments</key>\n\
               <array>\n\
                 <string>{}</string>\n\
               </array>\n\
               <key>RunAtLoad</key>\n\
               <true/>\n\
             </dict>\n\
             </plist>\n",
            xml_escape(&exe_str)
        );
        std::fs::create_dir_all(&agents_dir).map_err(|e| e.to_string())?;
        std::fs::write(&plist_path, plist).map_err(|e| e.to_string())?;
        Ok(())
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
        if !enabled {
            let _ = std::process::Command::new("reg")
                .args(["delete", KEY, "/v", "BlinkIM", "/f"])
                .creation_flags(CREATE_NO_WINDOW)
                .status();
            return Ok(());
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let quoted = format!("\"{}\"", exe.to_string_lossy());
        let status = std::process::Command::new("reg")
            .args(["add", KEY, "/v", "BlinkIM", "/t", "REG_SZ", "/d", &quoted, "/f"])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| e.to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err("reg add returned non-zero status".to_string())
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
            })
            .ok_or_else(|| "HOME is not set".to_string())?;
        let dir = base.join("autostart");
        let desktop_path = dir.join("blinkim.desktop");
        if !enabled {
            if desktop_path.exists() {
                std::fs::remove_file(&desktop_path).map_err(|e| e.to_string())?;
            }
            return Ok(());
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let content = format!(
            "[Desktop Entry]\nType=Application\nName=BlinkIM\nExec=\"{}\"\nX-GNOME-Autostart-enabled=true\n",
            exe.to_string_lossy().replace('"', "\\\"")
        );
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        std::fs::write(&desktop_path, content).map_err(|e| e.to_string())?;
        Ok(())
    }
}

pub(crate) fn sanitize_line(input: &str, max_chars: usize) -> String {
    let collapsed: String = input.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = collapsed.chars();
    let trimmed: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{trimmed}…")
    } else {
        trimmed
    }
}

fn encode_conv_id(conv_id: ConversationId) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for &b in &conv_id.0 {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn decode_conv_id(raw: &str) -> Option<ConversationId> {
    let bytes = raw.trim().as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let hex_val = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    };
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        let hi = hex_val(bytes[i * 2])?;
        let lo = hex_val(bytes[i * 2 + 1])?;
        *slot = (hi << 4) | lo;
    }
    Some(ConversationId(out))
}

#[allow(dead_code)]
fn format_toast_launch(conv_id: ConversationId) -> String {
    format!("conv={}", encode_conv_id(conv_id))
}

#[allow(dead_code)]
fn parse_toast_launch(args: &str) -> Option<ConversationId> {
    for part in args.trim().split('&') {
        if let Some(val) = part.trim().strip_prefix("conv=") {
            return decode_conv_id(val);
        }
    }
    None
}

#[allow(dead_code)]
fn toast_group_id(conv_id: ConversationId) -> String {
    encode_conv_id(conv_id).chars().take(16).collect()
}

#[allow(dead_code)]
fn toast_tag_id(seq: u64) -> String {
    format!("m{:015x}", seq & 0x0fff_ffff_ffff_ffff)
}

#[allow(dead_code)]
fn build_windows_toast_xml(conv_id: ConversationId, title: &str, body: &str) -> String {
    format!(
        "<toast launch=\"{}\" activationType=\"foreground\"><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        format_toast_launch(conv_id),
        xml_escape(title),
        xml_escape(body),
    )
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_and_truncates_notification_lines() {
        assert_eq!(sanitize_line("  hello\n\tworld  ", 20), "hello world");
        assert_eq!(sanitize_line("abcdef", 4), "abcd…");
    }

    #[test]
    fn encodes_and_parses_notification_conv_payload() {
        let mut raw = [0u8; 32];
        for (i, b) in raw.iter_mut().enumerate() {
            *b = (i as u8).wrapping_mul(17);
        }
        let cid = ConversationId(raw);
        let hex = encode_conv_id(cid);
        assert_eq!(hex.len(), 64);
        assert_eq!(decode_conv_id(&hex), Some(cid));
        assert_eq!(decode_conv_id(&hex.to_uppercase()), Some(cid));
        assert_eq!(decode_conv_id("deadbeef"), None);
        assert_eq!(decode_conv_id(&"z".repeat(64)), None);

        let launch = format_toast_launch(cid);
        assert_eq!(parse_toast_launch(&launch), Some(cid));
        assert_eq!(parse_toast_launch(&format!("action=open&{launch}&v=1")), Some(cid));
        assert_eq!(parse_toast_launch("action=dismiss"), None);

        assert_eq!(toast_group_id(cid).len(), 16);
        assert_eq!(toast_tag_id(42).len(), 16);
    }

    #[test]
    fn builds_escaped_windows_toast_xml() {
        let cid = ConversationId([0xab; 32]);
        let xml = build_windows_toast_xml(cid, "A & <B>", "say \"hi\" 'now'");
        assert!(xml.contains("template=\"ToastGeneric\""));
        assert!(xml.contains(&format!("launch=\"conv={}\"", "ab".repeat(32))));
        assert!(xml.contains("<text>A &amp; &lt;B&gt;</text>"));
        assert!(xml.contains("<text>say &quot;hi&quot; &apos;now&apos;</text>"));
    }

    #[test]
    fn pending_open_conversation_keeps_latest_and_drains() {
        let a = ConversationId([1; 32]);
        let b = ConversationId([2; 32]);
        let _ = take_pending_open_conversation();
        enqueue_open_conversation(a);
        enqueue_open_conversation(b);
        assert_eq!(take_pending_open_conversation(), Some(b));
        assert_eq!(take_pending_open_conversation(), None);
    }
}
