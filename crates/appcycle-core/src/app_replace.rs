//! 同卷原子切换。已有应用与暂存包一次交换，避免先移走旧版再恢复的空窗。
use rustix::fs::{CWD, RenameFlags, renameat_with};
use std::path::Path;

pub(crate) enum PreviousApp {
    Trash,
    Remove,
    Absent,
}

/// 调用方只传入本次创建并校验过的同级暂存目录。失败时不移动目标应用。
pub(crate) fn install_staged(
    staged: &Path,
    target: &Path,
    previous: PreviousApp,
) -> Result<(), String> {
    if staged == target || staged.parent() != target.parent() || !staged.is_absolute() {
        return Err(crate::i18n::pick(
            "应用与暂存目录必须位于同一目录",
            "App and staging directory must be in the same folder",
        )
        .into());
    }
    let is_bundle = |path: &Path| std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir());
    if !is_bundle(staged) {
        return Err(crate::i18n::pick("暂存应用目录无效", "Invalid staged app bundle").into());
    }
    let flags = match previous {
        PreviousApp::Absent => RenameFlags::NOREPLACE,
        _ if is_bundle(target) => RenameFlags::EXCHANGE,
        _ => {
            let _ = std::fs::remove_dir_all(staged);
            return Err(crate::i18n::pick(
                "原应用已移走或路径无效，已停止替换",
                "Original app was moved or is invalid; replacement aborted",
            )
            .into());
        }
    };
    if let Err(err) = renameat_with(CWD, staged, CWD, target, flags) {
        let _ = std::fs::remove_dir_all(staged);
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("应用切换失败，未替换目标：{err}"),
            crate::i18n::Locale::En => format!("App swap failed; target left unchanged: {err}"),
        });
    }

    // 交换成功后旧版位于 staged。清理出错时保留它并记录位置，不再改动已生效的新版。
    let cleanup = match previous {
        PreviousApp::Absent => return Ok(()),
        PreviousApp::Remove => std::fs::remove_dir_all(staged).map_err(|e| e.to_string()),
        PreviousApp::Trash => staged
            .to_str()
            .ok_or_else(|| crate::i18n::pick("路径编码无效", "Invalid path encoding").to_string())
            .and_then(crate::trash::move_to_trash),
    };
    if let Err(err) = cleanup {
        let detail = match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => {
                format!("旧版清理失败，请检查 {}（{err}）", staged.display())
            }
            crate::i18n::Locale::En => format!(
                "Failed to clean up previous version; check {} ({err})",
                staged.display()
            ),
        };
        crate::console_log::append_console_log(
            crate::i18n::pick("应用切换", "App Swap"),
            &detail,
            true,
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn with_stage(test: impl FnOnce(&Path, &Path)) {
        let root = crate::update_verify::create_secure_temp_dir("appcycle-switch").unwrap();
        let stage = root.join("stage.app");
        fs::create_dir(&stage).unwrap();
        fs::write(stage.join("version"), "new").unwrap();
        test(&stage, &root.join("target.app"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn exchanges_nonempty_bundles_and_cleans_previous() {
        with_stage(|stage, target| {
            fs::create_dir(target).unwrap();
            fs::write(target.join("old"), "old").unwrap();
            install_staged(stage, target, PreviousApp::Remove).unwrap();
            assert!(!stage.exists() && !target.join("old").exists());
            assert_eq!(fs::read(target.join("version")).unwrap(), b"new");
        });
    }

    #[test]
    fn missing_target_only_allowed_when_restoring() {
        with_stage(|stage, target| {
            assert!(install_staged(stage, target, PreviousApp::Trash).is_err());
            assert!(!target.exists());
        });
        with_stage(|stage, target| {
            install_staged(stage, target, PreviousApp::Absent).unwrap();
            assert_eq!(fs::read(target.join("version")).unwrap(), b"new");
        });
    }

    #[test]
    fn failed_exclusive_install_preserves_existing_app() {
        with_stage(|stage, target| {
            fs::create_dir(target).unwrap();
            fs::write(target.join("old"), "old").unwrap();
            let err = install_staged(stage, target, PreviousApp::Absent).unwrap_err();
            assert!(!err.contains("已恢复"));
            assert_eq!(fs::read(target.join("old")).unwrap(), b"old");
            assert!(!stage.exists());
        });
    }

    #[test]
    fn rejects_invalid_stage_and_link_target() {
        with_stage(|stage, target| {
            assert!(install_staged(stage, stage, PreviousApp::Remove).is_err());
            assert!(install_staged(target, stage, PreviousApp::Remove).is_err());
            assert!(stage.join("version").exists());
            let real = target.with_extension("original");
            fs::create_dir(&real).unwrap();
            std::os::unix::fs::symlink(&real, target).unwrap();
            assert!(install_staged(stage, target, PreviousApp::Remove).is_err());
            assert!(target.is_symlink() && real.exists());
        });
    }
}
