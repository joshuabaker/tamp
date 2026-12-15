//! "Notify when done", through Apple's UserNotifications framework: it asks
//! for permission with the standard system prompt and shows banners even while
//! Tamp is in front. Outside an app bundle (`tauri dev`) the framework crashes,
//! and unsigned builds are refused without a prompt, so those fall back to the
//! notification plugin.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, define_class, msg_send};
use objc2_foundation::{NSError, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationSettings,
    UNNotificationSound, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};
use tauri::{AppHandle, Runtime};
use tauri_plugin_notification::NotificationExt;

/// Whether macOS lets Tamp show notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Permission {
    /// Not checked yet.
    Unknown,
    /// Tamp hasn't asked yet.
    NotDetermined,
    /// Turned off in System Settings, or "Don't Allow" was chosen.
    Denied,
    Allowed,
}

static STATE: AtomicU8 = AtomicU8::new(0);

/// `UNErrorCodeNotificationsNotAllowed`: macOS gives this, without a prompt,
/// to apps that aren't properly code-signed (local builds). Signed builds get
/// the real "Allow notifications" prompt.
const NOTIFICATIONS_NOT_ALLOWED: isize = 1;

/// Set when UserNotifications refused an unsigned build; notifications then
/// go through the plugin for the rest of the run.
static FALLBACK: AtomicBool = AtomicBool::new(false);

fn store(permission: Permission) {
    STATE.store(permission as u8, Ordering::SeqCst);
}

/// The last permission read from macOS. Outside an app bundle (`tauri dev`)
/// the fallback plugin needs no permission, so it's Allowed.
pub fn permission() -> Permission {
    if !bundled() || FALLBACK.load(Ordering::SeqCst) {
        return Permission::Allowed;
    }
    match STATE.load(Ordering::SeqCst) {
        1 => Permission::NotDetermined,
        2 => Permission::Denied,
        3 => Permission::Allowed,
        _ => Permission::Unknown,
    }
}

/// True when running from a .app bundle, which UserNotifications needs.
fn bundled() -> bool {
    std::env::current_exe()
        .map(|p| p.to_string_lossy().contains(".app/Contents/MacOS/"))
        .unwrap_or(false)
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and this class
    // doesn't implement Drop.
    #[unsafe(super(NSObject))]
    #[name = "TampNotificationDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        /// Show the banner even when Tamp is the app in front.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            completion: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            completion.call((UNNotificationPresentationOptions::Banner
                | UNNotificationPresentationOptions::List
                | UNNotificationPresentationOptions::Sound,));
        }
    }
);

impl Delegate {
    fn new() -> Retained<Self> {
        let this = Self::alloc().set_ivars(());
        // SAFETY: NSObject's init.
        unsafe { msg_send![super(this), init] }
    }
}

fn center() -> Option<Retained<UNUserNotificationCenter>> {
    if !bundled() || FALLBACK.load(Ordering::SeqCst) {
        return None;
    }
    static DELEGATE: OnceLock<usize> = OnceLock::new();
    let center = UNUserNotificationCenter::currentNotificationCenter();
    DELEGATE.get_or_init(|| {
        let delegate = Delegate::new();
        center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        // The center holds its delegate weakly, so keep it for the app's life.
        Retained::into_raw(delegate) as usize
    });
    Some(center)
}

/// Reads the permission from macOS without asking or showing anything, then
/// calls `done` with it.
pub fn refresh(done: impl Fn(Permission) + Send + 'static) {
    let Some(center) = center() else {
        done(Permission::Allowed);
        return;
    };
    let block = RcBlock::new(move |settings: std::ptr::NonNull<UNNotificationSettings>| {
        // SAFETY: the framework passes a valid settings object.
        let status = unsafe { settings.as_ref() }.authorizationStatus();
        let permission = if status == UNAuthorizationStatus::NotDetermined {
            Permission::NotDetermined
        } else if status == UNAuthorizationStatus::Denied {
            Permission::Denied
        } else {
            // Authorized, Provisional or Ephemeral.
            Permission::Allowed
        };
        store(permission);
        done(permission);
    });
    center.getNotificationSettingsWithCompletionHandler(&block);
}

/// Shows the system "Allow notifications" prompt if Tamp hasn't asked before,
/// then calls `done` with whether notifications are allowed. Once the person
/// has decided, macOS answers straight away without showing anything.
pub fn request(done: impl Fn(bool) + Send + 'static) {
    let Some(center) = center() else {
        done(true);
        return;
    };
    let block = RcBlock::new(move |granted: Bool, error: *mut NSError| {
        let mut granted = granted.as_bool();
        // SAFETY: the framework passes a valid error or null.
        if let Some(error) = unsafe { error.as_ref() }
            && error.code() == NOTIFICATIONS_NOT_ALLOWED
        {
            // An unsigned build: macOS refuses without asking. Use the older
            // notification API for the rest of this run instead.
            FALLBACK.store(true, Ordering::SeqCst);
            granted = true;
        }
        store(if granted {
            Permission::Allowed
        } else {
            Permission::Denied
        });
        done(granted);
    });
    center.requestAuthorizationWithOptions_completionHandler(
        UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
        &block,
    );
}

/// Posts a notification now.
pub fn show<R: Runtime>(app: &AppHandle<R>, title: &str, body: &str) {
    let Some(center) = center() else {
        let _ = app.notification().builder().title(title).body(body).show();
        return;
    };
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(title));
    content.setBody(&NSString::from_str(body));
    content.setSound(Some(&UNNotificationSound::defaultSound()));
    let id = format!(
        "tamp-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    );
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str(&id),
        &content,
        None,
    );
    center.addNotificationRequest_withCompletionHandler(&request, None);
}
