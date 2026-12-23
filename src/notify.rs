//! macOS 原生 `UNUserNotificationCenter` 通知封装（带 AppCycle 自身应用图标）。
//! 开发期通过 `cargo run`（非 `.app` bundle）运行时自动回退至 `osascript`。

use std::sync::atomic::{AtomicU64, Ordering};

static NOTIF_SEQ: AtomicU64 = AtomicU64::new(1);

#[cfg(target_os = "macos")]
#[link(name = "UserNotifications", kind = "framework")]
unsafe extern "C" {}

#[cfg(target_os = "macos")]
fn is_running_in_app_bundle() -> bool {
    std::env::current_exe()
        .map(|p| {
            let s = p.to_string_lossy();
            s.contains(".app/Contents/MacOS/")
        })
        .unwrap_or(false)
}

/// 在应用启动时请求一次 macOS 系统通知权限（仅 `.app` bundle 模式下执行）。
pub fn request_notification_permission() {
    #[cfg(target_os = "macos")]
    {
        if !is_running_in_app_bundle() {
            return;
        }
        use block2::RcBlock;
        use objc2::msg_send;
        use objc2::rc::autoreleasepool;
        use objc2::runtime::{AnyClass, AnyObject, Bool};

        autoreleasepool(|_| {
            let Some(cls) = AnyClass::get(c"UNUserNotificationCenter") else {
                return;
            };
            unsafe {
                let center: *mut AnyObject = msg_send![cls, currentNotificationCenter];
                if center.is_null() {
                    return;
                }
                // UNAuthorizationOptionBadge (1) | Sound (2) | Alert (4) = 7
                let options: usize = 7;
                let completion = RcBlock::new(|_granted: Bool, _err: *mut AnyObject| {});
                let _: () = msg_send![
                    center,
                    requestAuthorizationWithOptions: options,
                    completionHandler: &*completion
                ];
            }
        });
    }
}

/// 发送带 AppCycle 原生应用图标的系统通知；非 `.app` 环境优雅回退至 `osascript`。
pub fn send_native_notification(title: &str, body: &str) {
    #[cfg(target_os = "macos")]
    {
        if is_running_in_app_bundle() && post_un_notification(title, body) {
            return;
        }
    }
    appcycle_core::watcher::send_macos_notification(title, body);
}

#[cfg(target_os = "macos")]
fn post_un_notification(title: &str, body: &str) -> bool {
    use block2::RcBlock;
    use objc2::msg_send;
    use objc2::rc::autoreleasepool;
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2_foundation::NSString;

    autoreleasepool(|_| {
        let (Some(center_cls), Some(content_cls), Some(request_cls)) = (
            AnyClass::get(c"UNUserNotificationCenter"),
            AnyClass::get(c"UNMutableNotificationContent"),
            AnyClass::get(c"UNNotificationRequest"),
        ) else {
            return false;
        };

        let seq = NOTIF_SEQ.fetch_add(1, Ordering::Relaxed);
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let identifier = NSString::from_str(&format!("appcycle-{}-{}", ts, seq));
        let ns_title = NSString::from_str(title);
        let ns_body = NSString::from_str(body);

        unsafe {
            let center: *mut AnyObject = msg_send![center_cls, currentNotificationCenter];
            if center.is_null() {
                return false;
            }
            let alloc: *mut AnyObject = msg_send![content_cls, alloc];
            if alloc.is_null() {
                return false;
            }
            let content: *mut AnyObject = msg_send![alloc, init];
            if content.is_null() {
                return false;
            }
            let _: () = msg_send![content, setTitle: &*ns_title];
            let _: () = msg_send![content, setBody: &*ns_body];
            let trigger: *const AnyObject = std::ptr::null();
            let req: *mut AnyObject = msg_send![
                request_cls,
                requestWithIdentifier: &*identifier,
                content: content,
                trigger: trigger
            ];
            if req.is_null() {
                let _: () = msg_send![content, release];
                return false;
            }
            let completion = RcBlock::new(|_err: *mut AnyObject| {});
            let _: () = msg_send![
                center,
                addNotificationRequest: req,
                withCompletionHandler: &*completion
            ];
            let _: () = msg_send![content, release];
        }
        true
    })
}
