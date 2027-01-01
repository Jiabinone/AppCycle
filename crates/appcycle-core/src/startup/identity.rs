use std::path::Path;

use plist::{Dictionary, Value};

use super::{ensure_regular_startup_plist, is_allowed_startup_plist, is_valid_launchd_label};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::plist_safe::read_plist_value_safe;

fn protected_label(label: &str) -> bool {
    label.trim().to_ascii_lowercase().starts_with("com.apple.")
}

fn verify_label(dict: &Dictionary, expected: &str, loc: Locale) -> Result<(), String> {
    let actual = dict.get("Label").and_then(Value::as_string).unwrap_or("");
    if protected_label(expected) || protected_label(actual) {
        return Err(pick_for(
            loc,
            "Apple 系统服务受保护，无法更改",
            "Apple system services are protected and cannot be modified.",
        )
        .into());
    }
    if actual != expected
        || actual.is_empty()
        || actual != actual.trim()
        || actual.chars().any(char::is_control)
    {
        return Err(pick_for(
            loc,
            "服务标签已变或无效，请刷新后重新选择",
            "The service label changed or is invalid. Refresh and select again.",
        )
        .into());
    }
    Ok(())
}

fn read_labelled_dictionary(
    path: &Path,
    expected: &str,
    loc: Locale,
) -> Result<Dictionary, String> {
    let Some(dict) = read_plist_value_safe(path)?.into_dictionary() else {
        return Err(pick_for(
            loc,
            "启动配置格式无效，请刷新后重试",
            "Invalid startup configuration. Refresh and try again.",
        )
        .into());
    };
    verify_label(&dict, expected, loc)?;
    Ok(dict)
}

/// 只使用已验证标签的那份配置，避免校验后重新读取另一份内容再写回。
pub(super) fn checked_plist(path: &Path, expected: &str) -> Result<Dictionary, String> {
    let loc = current_locale();
    if !is_allowed_startup_plist(path) {
        return Err(crate::i18n_core::fmt1(
            loc,
            "不允许操作此启动配置路径：",
            "Startup path is not in the allowlist: ",
            path.display(),
        ));
    }
    ensure_regular_startup_plist(path)?;
    let dict = read_labelled_dictionary(path, expected, loc)?;
    if path.starts_with("/Library") && !is_valid_launchd_label(expected) {
        return Err(pick_for(
            loc,
            "系统服务标签无效，无法更改",
            "Invalid system service label. No changes made.",
        )
        .into());
    }
    Ok(dict)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(label: &str) -> Dictionary {
        let mut dict = Dictionary::new();
        dict.insert("Label".into(), Value::String(label.into()));
        dict.insert("Program".into(), Value::String("/example/helper".into()));
        dict
    }

    #[test]
    fn launchd_identity_requires_the_same_raw_non_apple_label() {
        for loc in [Locale::ZhHans, Locale::En] {
            let label = "org.example.İstanbul 同步";
            let original = config(label);
            assert!(verify_label(&original, label, loc).is_ok());
            for other in ["org.example.istanbul 同步", "org.example.New", "", " "] {
                assert!(verify_label(&original, other, loc).is_err());
            }
            for invalid in [
                "",
                " ",
                "org.test\nagent",
                "com.Apple.test",
                " com.apple.test",
            ] {
                assert!(verify_label(&config(invalid), invalid, loc).is_err());
            }
            assert!(verify_label(&Dictionary::new(), label, loc).is_err());
            let mut malformed = original.clone();
            malformed.insert("Label".into(), Value::Boolean(true));
            assert!(verify_label(&malformed, label, loc).is_err());
            let message = verify_label(&original, "org.other", loc).expect_err("changed");
            assert!(message.contains(pick_for(loc, "刷新", "Refresh")));
        }
    }

    #[test]
    fn replacing_a_plist_at_the_same_path_invalidates_the_old_service() {
        let dir = crate::update_verify::create_secure_temp_dir("startup-identity").expect("temp");
        let path = dir.join("sync.plist");
        let old = "org.example.original";
        let new = "org.example.replacement";
        Value::Dictionary(config(old))
            .to_file_xml(&path)
            .expect("old");
        let original = read_labelled_dictionary(&path, old, Locale::En).expect("verified");
        assert_eq!(
            original.get("Program").and_then(Value::as_string),
            Some("/example/helper")
        );
        Value::Dictionary(config(new))
            .to_file_xml(&path)
            .expect("new");
        assert!(read_labelled_dictionary(&path, old, Locale::En).is_err());
        assert!(read_labelled_dictionary(&path, new, Locale::ZhHans).is_ok());
        Value::Array(Vec::new()).to_file_xml(&path).expect("array");
        assert!(read_labelled_dictionary(&path, new, Locale::En).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
