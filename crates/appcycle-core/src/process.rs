use std::path::Path;
use std::process::Command;

use crate::fs_utils::escape_applescript_string;
use crate::proc_ffi::is_protected_bundle_or_app_name;

/// 判断退出错误是否由用户在应用“未保存更改”弹窗中主动点击「取消」产生（AppleEvent `-128`）。
pub fn is_user_canceled_quit_error(err: &str) -> bool {
    err.contains("(-128)") || err.contains("User canceled") || err.contains("用户已取消退出")
}

/// 通过 CoreServices 原生 `typeKernelProcessID` AppleEvent 精确向指定内核 `PID` 发送 `kAEQuitApplication`（3 秒超时）。
/// 完全绑定物理 `PID`，零 `osascript`、零 `CFBundleIdentifier`/应用名查找，从根源阻断伪造 `bundle_id` 跨应用误退攻击。
#[cfg(target_os = "macos")]
pub fn quit_app_by_pid(pid: u32) -> Result<(), String> {
    use std::ffi::{c_int, c_void};

    #[repr(C, packed(2))]
    struct AeDesc {
        descriptor_type: u32,
        data_handle: *mut c_void,
    }

    #[link(name = "CoreServices", kind = "framework")]
    unsafe extern "C" {
        fn AECreateDesc(
            type_code: u32,
            data_ptr: *const c_void,
            data_size: isize,
            result: *mut AeDesc,
        ) -> i32;
        fn AECreateAppleEvent(
            event_class: u32,
            event_id: u32,
            target: *const AeDesc,
            return_id: i16,
            transaction_id: i32,
            result: *mut AeDesc,
        ) -> i32;
        fn AESendMessage(
            event: *const AeDesc,
            reply: *mut AeDesc,
            send_mode: i32,
            time_out_in_ticks: isize,
        ) -> i32;
        fn AEGetParamPtr(
            event: *const AeDesc,
            keyword: u32,
            desired_type: u32,
            actual_type: *mut u32,
            data_ptr: *mut c_void,
            maximum_size: isize,
            actual_size: *mut isize,
        ) -> i32;
        fn AEDisposeDesc(the_ae_desc: *mut AeDesc) -> i32;
    }

    let Ok(pid_i32) = i32::try_from(pid) else {
        return Err(crate::i18n::pick("无效的目标 PID", "Invalid target PID").into());
    };
    if pid_i32 <= 1 || pid == std::process::id() {
        return Err(crate::i18n::pick(
            "已拦截：禁止向系统根进程或 AppCycle 自身发送退出事件",
            "Blocked: cannot send quit event to system root process or AppCycle itself",
        )
        .into());
    }

    const TYPE_KERNEL_PROCESS_ID: u32 = 0x6b70_6964; // 'kpid'
    const K_CORE_EVENT_CLASS: u32 = 0x6165_7674; // 'aevt'
    const K_AE_QUIT_APPLICATION: u32 = 0x7175_6974; // 'quit'
    const KEY_ERROR_NUMBER: u32 = 0x6572_726e; // 'errn'
    const TYPE_SINT32: u32 = 0x6c6f_6e67; // 'long'
    const K_AE_WAIT_REPLY: i32 = 0x0000_0003;
    const K_AE_CAN_INTERACT: i32 = 0x0000_0020;
    const TIMEOUT_3_SECS_TICKS: isize = 180; // 60 ticks/sec * 3s

    unsafe {
        let mut target = AeDesc {
            descriptor_type: 0,
            data_handle: std::ptr::null_mut(),
        };
        let s_desc = AECreateDesc(
            TYPE_KERNEL_PROCESS_ID,
            (&pid_i32 as *const c_int).cast::<c_void>(),
            std::mem::size_of::<c_int>() as isize,
            &mut target,
        );
        if s_desc != 0 {
            return Err(match crate::i18n::current_locale() {
                crate::i18n::Locale::ZhHans => {
                    format!("构造退出事件目标失败 (OSStatus={})", s_desc)
                }
                crate::i18n::Locale::En => format!(
                    "Failed to construct quit event target (OSStatus={})",
                    s_desc
                ),
            });
        }

        let mut event = AeDesc {
            descriptor_type: 0,
            data_handle: std::ptr::null_mut(),
        };
        let s_evt = AECreateAppleEvent(
            K_CORE_EVENT_CLASS,
            K_AE_QUIT_APPLICATION,
            &target,
            -1,
            0,
            &mut event,
        );
        let _ = AEDisposeDesc(&mut target);
        if s_evt != 0 {
            return Err(match crate::i18n::current_locale() {
                crate::i18n::Locale::ZhHans => {
                    format!("构造退出 AppleEvent 失败 (OSStatus={})", s_evt)
                }
                crate::i18n::Locale::En => {
                    format!("Failed to construct quit AppleEvent (OSStatus={})", s_evt)
                }
            });
        }

        let mut reply = AeDesc {
            descriptor_type: 0,
            data_handle: std::ptr::null_mut(),
        };
        let s_send = AESendMessage(
            &event,
            &mut reply,
            K_AE_WAIT_REPLY | K_AE_CAN_INTERACT,
            TIMEOUT_3_SECS_TICKS,
        );
        let _ = AEDisposeDesc(&mut event);

        let mut app_err: i32 = 0;
        if s_send == 0 {
            let mut actual_type: u32 = 0;
            let mut actual_size: isize = 0;
            let _ = AEGetParamPtr(
                &reply,
                KEY_ERROR_NUMBER,
                TYPE_SINT32,
                &mut actual_type,
                (&mut app_err as *mut i32).cast::<c_void>(),
                std::mem::size_of::<i32>() as isize,
                &mut actual_size,
            );
        }
        let _ = AEDisposeDesc(&mut reply);

        let code = if s_send != 0 { s_send } else { app_err };
        match code {
            0 | -600 | -609 => Ok(()), // 0=成功, -600=procNotFound(已退出), -609=connectionInvalid(退出断开)
            -128 => Err(crate::i18n::pick(
                "用户已取消退出（应用存在未保存的更改）",
                "User canceled quit (app has unsaved changes)",
            )
            .into()),
            -1712 => Err(crate::i18n::pick(
                "应用超过 3 秒未响应退出请求",
                "App did not respond to quit request within 3 seconds",
            )
            .into()),
            other => Err(match crate::i18n::current_locale() {
                crate::i18n::Locale::ZhHans => format!("应用未完成退出请求 (AppleEvent={})", other),
                crate::i18n::Locale::En => {
                    format!("App did not complete quit request (AppleEvent={})", other)
                }
            }),
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn quit_app_by_pid(_pid: u32) -> Result<(), String> {
    Err(crate::i18n::pick(
        "当前平台不支持 AppleEvent 退出",
        "AppleEvent quit is not supported on this platform",
    )
    .into())
}

/// 通过 AppleScript 优雅退出正在运行的 macOS 应用（优先按 Bundle ID，内置 3 秒超时与核心宿主防伪造保护）。
pub fn quit_app(bundle_id: &str, app_name: &str) -> Result<(), String> {
    if is_protected_bundle_or_app_name(bundle_id, app_name) {
        let target = if app_name.trim().is_empty() {
            bundle_id
        } else {
            app_name
        };
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => {
                format!(
                    "已拦截：{} 属于系统核心桌面宿主或受保护应用，禁止发送退出指令",
                    target
                )
            }
            crate::i18n::Locale::En => {
                format!(
                    "Blocked: {} is a core system host or protected app and cannot be quit",
                    target
                )
            }
        });
    }
    let inner = if !bundle_id.trim().is_empty() {
        format!(
            "tell application id \"{}\" to quit",
            escape_applescript_string(bundle_id.trim())
        )
    } else if !app_name.trim().is_empty() {
        format!(
            "tell application \"{}\" to quit",
            escape_applescript_string(app_name.trim())
        )
    } else {
        return Err(crate::i18n::pick(
            "缺少应用标识，无法发送退出请求",
            "Missing app identifier; cannot send quit request",
        )
        .into());
    };
    let script = format!("with timeout of 3 seconds\n{}\nend timeout", inner);
    let out = Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(&script)
        .output()
        .map_err(|e| {
            format!(
                "{}: {}",
                crate::i18n::pick("调用 osascript 失败", "Failed to run osascript"),
                e
            )
        })?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if err.contains("(-128)") || err.contains("User canceled") {
            Err(crate::i18n::pick(
                "用户已取消退出（应用存在未保存的更改）",
                "User canceled quit (app has unsaved changes)",
            )
            .into())
        } else if err.contains("(-1712)") || err.contains("timed out") {
            Err(crate::i18n::pick(
                "应用超过 3 秒未响应退出请求",
                "App did not respond to quit request within 3 seconds",
            )
            .into())
        } else if err.is_empty() {
            Err(
                crate::i18n::pick("应用未响应退出请求", "App did not respond to quit request")
                    .into(),
            )
        } else {
            Err(err)
        }
    }
}

/// 将普通字面量路径转义为 POSIX Extended Regex 字面量，防止 `.`、`+`、`(`、`)` 等字符在 `pkill -f` 中误匹配。
pub fn escape_regex_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        if matches!(
            ch,
            '.' | '^' | '$' | '*' | '+' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '\\'
        ) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// 构造 `pkill -f` 使用的前缀锚定正则（防止匹配到命令行参数含该路径的无关进程）。
pub fn build_app_pkill_pattern(app_path: &str) -> String {
    let needle = format!("{}/Contents/", app_path.trim_end_matches('/'));
    format!("^{}", escape_regex_literal(&needle))
}

/// 强制终止 `.app` 对应的所有运行中进程。
pub fn force_quit_app(app_path: &str) -> Result<(), String> {
    let pattern = build_app_pkill_pattern(app_path);
    let out = Command::new("/usr/bin/pkill")
        .args(["-9", "-f", "--", &pattern])
        .output()
        .map_err(|e| {
            format!(
                "{}: {}",
                crate::i18n::pick("调用 pkill 失败", "Failed to run pkill"),
                e
            )
        })?;
    if out.status.success() || out.status.code() == Some(1) {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(err)
    }
}

/// 读取 `.app` 真实 `codesign` 签名开发者与公证摘要（按需调用，避免全量启动变慢）。
pub fn inspect_codesign(app_path: &Path) -> Option<String> {
    let out = Command::new("/usr/bin/codesign")
        .args(["-dv", "--verbose=2", "--"])
        .arg(app_path)
        .output()
        .ok()?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    for line in stderr.lines() {
        if let Some(rest) = line.strip_prefix("Authority=") {
            return Some(rest.trim().to_string());
        }
    }
    if stderr.contains("Signature=adhoc") {
        return Some(crate::i18n::pick("Ad-hoc 本地签名", "Local Ad-hoc Signature").into());
    }
    None
}

/// 复制文本到 macOS 剪贴板（pbcopy）。
pub fn copy_to_clipboard(text: &str) -> Result<(), String> {
    use std::io::Write;
    use std::process::Stdio;

    let mut child = Command::new("/usr/bin/pbcopy")
        .env("LC_CTYPE", "UTF-8")
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| {
            format!(
                "{}: {}",
                crate::i18n::pick("无法调用 pbcopy", "Unable to invoke pbcopy"),
                e
            )
        })?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(text.as_bytes()).map_err(|e| {
            format!(
                "{}: {}",
                crate::i18n::pick("写入剪贴板失败", "Failed to write to clipboard"),
                e
            )
        })?;
    }
    let status = child.wait().map_err(|e| {
        format!(
            "{}: {}",
            crate::i18n::pick("等待 pbcopy 失败", "Failed waiting for pbcopy"),
            e
        )
    })?;
    if status.success() {
        Ok(())
    } else {
        Err(crate::i18n::pick("复制到剪贴板失败", "Failed to copy to clipboard").into())
    }
}

/// 从 macOS 剪贴板读取文本（pbpaste）；若包含非 UTF-8 数据则在丢弃前挥发性清零原始字节。
pub fn read_from_clipboard() -> Option<String> {
    let mut out = Command::new("/usr/bin/pbpaste")
        .env("LC_CTYPE", "UTF-8")
        .output()
        .ok()?;
    if !out.status.success() {
        crate::brew_askpass::zeroize_bytes(&mut out.stdout);
        return None;
    }
    match String::from_utf8(out.stdout) {
        Ok(s) => Some(s),
        Err(err) => {
            let mut bytes = err.into_bytes();
            crate::brew_askpass::zeroize_bytes(&mut bytes);
            None
        }
    }
}
