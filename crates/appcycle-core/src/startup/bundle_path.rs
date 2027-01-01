/// 沿原文的斜杠边界查找最外层应用，避免 Unicode 大小写转换改变字节偏移。
pub(crate) fn outer_app_path(program: &str) -> Option<&str> {
    program.match_indices('/').find_map(|(end, _)| {
        let prefix = program.get(..end)?;
        let (stem, ext) = prefix.rsplit('/').next()?.rsplit_once('.')?;
        (!stem.is_empty() && ext.eq_ignore_ascii_case("app")).then_some(prefix)
    })
}

#[cfg(test)]
mod tests {
    use super::outer_app_path;
    use crate::startup::infer_startup_publisher;

    #[test]
    fn keeps_original_unicode_offsets_and_uses_outer_bundle() {
        let prog = "/İİİİ/工作区/İ绘图.ApP/助理.app/Contents/助手";
        assert_eq!(outer_app_path(prog), Some("/İİİİ/工作区/İ绘图.ApP"));
        assert_eq!(infer_startup_publisher("helper", Some(prog)), "İ绘图");
        assert_eq!(outer_app_path("工具.APP/助手"), Some("工具.APP"));
    }

    #[test]
    fn ignores_empty_stems_and_non_bundle_paths() {
        for path in ["", "sh", "/.app/bin", "/Foo.appcache/bin", "/Foo.app"] {
            assert_eq!(outer_app_path(path), None);
        }
        assert_eq!(
            infer_startup_publisher("helper", None),
            infer_startup_publisher("helper", Some("/bin/sh"))
        );
    }

    #[test]
    fn preserves_label_and_homebrew_precedence() {
        let prog = Some("/opt/Homebrew/Caskroom/Foo.APP/Contents/helper");
        assert_eq!(infer_startup_publisher("org.vendor.helper", prog), "vendor");
        assert_eq!(infer_startup_publisher("helper", prog), "Homebrew");
    }
}
