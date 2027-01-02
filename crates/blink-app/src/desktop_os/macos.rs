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
            unsafe {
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

pub(super) fn set_dock_badge(unread: u32) {
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        if app.is_null() {
            return;
        }
        let tile: *mut AnyObject = msg_send![app, dockTile];
        if tile.is_null() {
            return;
        }
        if unread > 0 {
            let label = NSString::from_str(&unread.to_string());
            let _: () = msg_send![tile, setBadgeLabel: &*label];
        } else {
            let nil: *const AnyObject = std::ptr::null();
            let _: () = msg_send![tile, setBadgeLabel: nil];
        }
    }
}

pub(super) fn request_dock_attention() {
    const INFORMATIONAL_REQUEST: usize = 10;
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        if app.is_null() {
            return;
        }
        let _: isize = msg_send![app, requestUserAttention: INFORMATIONAL_REQUEST];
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
