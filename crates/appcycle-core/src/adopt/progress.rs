use crate::homebrew::parse_brew_percent;
use crate::i18n::{Locale, pick_for};

/// 两条输出流共享同一阶段，只接受更靠后的进度。最终成功由进程退出状态确认。
pub(super) fn next(current: f32, line: &str, loc: Locale) -> Option<(f32, String)> {
    let (ratio, label) = if line.contains("was successfully installed") {
        (
            0.98,
            pick_for(loc, "Homebrew 接管完成", "Homebrew adoption complete"),
        )
    } else if line.contains("Installing Cask")
        || line.contains("Moving App")
        || line.contains("Adopting")
    {
        (
            0.82,
            pick_for(
                loc,
                "正在接管并写入 Caskroom…",
                "Adopting and registering in Caskroom…",
            ),
        )
    } else if let Some(pct) = parse_brew_percent(line) {
        let ratio = 0.20 + 0.55 * pct;
        return (ratio > current).then(|| {
            let label = pick_for(loc, "下载中", "Downloading");
            (ratio, format!("{label} {}%", (pct * 100.0).round() as u32))
        });
    } else if line.contains("Downloading") || line.contains("Fetching") {
        (0.20, pick_for(loc, "准备下载…", "Preparing download…"))
    } else {
        return None;
    };
    (ratio > current).then(|| (ratio, label.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_percentages_never_replace_registration_or_completion() {
        for (loc, finished) in [
            (Locale::ZhHans, "Homebrew 接管完成"),
            (Locale::En, "Homebrew adoption complete"),
        ] {
            let advance = |ratio, line| next(ratio, line, loc).expect("progress");
            let (start, _) = advance(0.12, "Fetching sample");
            let (half, text) = advance(start, "### 50%");
            assert!(text.contains("50%") && half > start);
            assert!(next(half, "50%", loc).is_none());
            assert!(next(half, "25%", loc).is_none());
            let (full, _) = advance(half, "Downloading sample 100%");
            for line in ["Installing Cask sample", "Moving App", "Adopting sample"] {
                let (registered, label) = advance(full, line);
                assert!(registered > full && label.contains("Caskroom"));
                assert!(next(registered, "99%", loc).is_none());
                let (done, label) = advance(registered, "sample was successfully installed");
                assert!(done > registered && done < 1.0);
                assert_eq!(label, finished);
                assert!(next(done, line, loc).is_none());
                assert!(next(done, "Downloading sample", loc).is_none());
            }
        }
    }

    #[test]
    fn ignores_out_of_range_values_and_keeps_command_output_out_of_ui() {
        for line in ["101%", "NaN%", "inf%", "-1%", "unknown"] {
            assert!(next(0.12, line, Locale::En).is_none());
        }
        let (_, label) = next(0.12, "Downloading /private/example", Locale::En).expect("start");
        assert!(!label.contains("/private"));
        assert!(next(1.0, "sample was successfully installed", Locale::En).is_none());
    }
}
