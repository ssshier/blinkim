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
