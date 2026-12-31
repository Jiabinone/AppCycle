use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::Serialize;

use super::{BrewfileEntry, BrewfileEntryKind};
use crate::fs_utils::{
    compact_local_timestamp_now, home_dir, unique_export_path, write_file_atomic_nofollow,
};
use crate::homebrew::is_valid_brew_package_name;
use crate::i18n::{Locale, pick_for};
use crate::plist_safe::sanitize_terminal_text;

/// 换机迁移差异分类汇总统计。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct MigrationDiffSummary {
    pub total_count: usize,
    pub installed_count: usize,
    pub missing_total: usize,
    pub missing_auto_installable: usize,
    pub missing_manual_or_mas: usize,
    pub third_party_tap_count: usize,
}

/// 判断条目是否涉及第三方 Tap 或带 `/` 的外部仓库包。
pub fn is_third_party_tap_entry(entry: &BrewfileEntry) -> bool {
    entry.kind == BrewfileEntryKind::Tap || entry.name.contains('/')
}

/// 统计导入清单与本机比对后的分类差异计数。
pub fn summarize_migration_diff(entries: &[BrewfileEntry]) -> MigrationDiffSummary {
    let mut summary = MigrationDiffSummary {
        total_count: entries.len(),
        ..Default::default()
    };
    for entry in entries {
        if is_third_party_tap_entry(entry) {
            summary.third_party_tap_count += 1;
        }
        if entry.installed {
            summary.installed_count += 1;
        } else {
            summary.missing_total += 1;
            match entry.kind {
                BrewfileEntryKind::Tap | BrewfileEntryKind::Formula | BrewfileEntryKind::Cask => {
                    summary.missing_auto_installable += 1;
                }
                BrewfileEntryKind::Mas | BrewfileEntryKind::Manual => {
                    summary.missing_manual_or_mas += 1;
                }
            }
        }
    }
    summary
}

fn sanitize_checklist_text(raw: &str) -> String {
    let stripped = sanitize_terminal_text(raw);
    let mut out = String::with_capacity(stripped.len().min(160));
    let mut prev_space = false;
    for ch in stripped.chars() {
        if out.chars().count() >= 160 {
            break;
        }
        if matches!(
            ch,
            '`' | ';' | '&' | '|' | '$' | '<' | '>' | '\\' | '[' | ']'
        ) {
            if !prev_space && !out.is_empty() {
                out.push(' ');
                prev_space = true;
            }
            continue;
        }
        if ch.is_whitespace() {
            if !prev_space && !out.is_empty() {
                out.push(' ');
                prev_space = true;
            }
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out.trim().to_string()
}

fn entry_kind_label(kind: BrewfileEntryKind, locale: Locale) -> &'static str {
    match kind {
        BrewfileEntryKind::Tap => pick_for(locale, "Tap 源", "Tap"),
        BrewfileEntryKind::Formula => "Formula",
        BrewfileEntryKind::Cask => "Cask",
        BrewfileEntryKind::Mas => "App Store",
        BrewfileEntryKind::Manual => pick_for(locale, "手动安装", "Manual"),
    }
}

fn brew_single_command(entry: &BrewfileEntry) -> Option<String> {
    if !is_valid_brew_package_name(&entry.name) {
        return None;
    }
    match entry.kind {
        BrewfileEntryKind::Tap => Some(format!("brew tap {}", entry.name)),
        BrewfileEntryKind::Formula => Some(format!("brew install {}", entry.name)),
        BrewfileEntryKind::Cask => Some(format!("brew install --cask {}", entry.name)),
        BrewfileEntryKind::Mas | BrewfileEntryKind::Manual => None,
    }
}

fn build_combined_brew_command(auto_entries: &[&BrewfileEntry]) -> Option<String> {
    let mut taps = Vec::new();
    let mut formulae = Vec::new();
    let mut casks = Vec::new();
    for entry in auto_entries {
        if !is_valid_brew_package_name(&entry.name) {
            continue;
        }
        match entry.kind {
            BrewfileEntryKind::Tap => taps.push(entry.name.as_str()),
            BrewfileEntryKind::Formula => formulae.push(entry.name.as_str()),
            BrewfileEntryKind::Cask => casks.push(entry.name.as_str()),
            BrewfileEntryKind::Mas | BrewfileEntryKind::Manual => {}
        }
    }
    let mut parts = Vec::new();
    for tap in taps {
        parts.push(format!("brew tap {tap}"));
    }
    if !formulae.is_empty() {
        parts.push(format!("brew install {}", formulae.join(" ")));
    }
    if !casks.is_empty() {
        parts.push(format!("brew install --cask {}", casks.join(" ")));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" && "))
    }
}

/// 生成中英双语换机迁移差异待办清单（Markdown Checklist）。
pub fn format_migration_diff_markdown(entries: &[BrewfileEntry], locale: Locale) -> String {
    let summary = summarize_migration_diff(entries);
    let mut out = String::new();

    out.push_str(pick_for(
        locale,
        "# AppCycle 换机迁移差异待办清单\n\n",
        "# AppCycle Migration Diff Checklist\n\n",
    ));
    match locale {
        Locale::ZhHans => {
            let _ = writeln!(out, "- 总计条目：{}", summary.total_count);
            let _ = writeln!(out, "- 本机已安装：{}", summary.installed_count);
            let _ = writeln!(
                out,
                "- 缺失可自动安装（Homebrew）：{}",
                summary.missing_auto_installable
            );
            let _ = writeln!(
                out,
                "- 缺失需手动 / App Store 安装：{}",
                summary.missing_manual_or_mas
            );
            let _ = writeln!(
                out,
                "- 第三方 Tap 风险项：{}\n",
                summary.third_party_tap_count
            );
        }
        Locale::En => {
            let _ = writeln!(out, "- Total entries: {}", summary.total_count);
            let _ = writeln!(out, "- Installed locally: {}", summary.installed_count);
            let _ = writeln!(
                out,
                "- Missing (Auto-installable via Homebrew): {}",
                summary.missing_auto_installable
            );
            let _ = writeln!(
                out,
                "- Missing (Manual / App Store): {}",
                summary.missing_manual_or_mas
            );
            let _ = writeln!(
                out,
                "- Third-party Tap items: {}\n",
                summary.third_party_tap_count
            );
        }
    }

    if entries.is_empty() {
        out.push_str(pick_for(
            locale,
            "当前暂无已导入的比对条目。\n",
            "No imported entries to compare.\n",
        ));
        return out;
    }

    let mut auto_missing: Vec<&BrewfileEntry> = entries
        .iter()
        .filter(|e| {
            !e.installed
                && matches!(
                    e.kind,
                    BrewfileEntryKind::Tap | BrewfileEntryKind::Formula | BrewfileEntryKind::Cask
                )
        })
        .collect();
    auto_missing.sort_by(|a, b| {
        (a.kind as u8)
            .cmp(&(b.kind as u8))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    out.push_str(pick_for(
        locale,
        "## 待自动安装（Homebrew）\n\n",
        "## Auto-installable (Homebrew)\n\n",
    ));
    if auto_missing.is_empty() {
        out.push_str(pick_for(
            locale,
            "无缺失的 Homebrew 条目。\n\n",
            "No missing Homebrew entries.\n\n",
        ));
    } else {
        for entry in &auto_missing {
            let kind_lbl = entry_kind_label(entry.kind, locale);
            let safe_name = sanitize_checklist_text(&entry.name);
            let risk_tag = if is_third_party_tap_entry(entry) {
                pick_for(locale, " · 第三方 Tap", " · 3rd-party Tap")
            } else {
                ""
            };
            if let Some(cmd) = brew_single_command(entry) {
                let _ = writeln!(out, "- [ ] [{kind_lbl}{risk_tag}] `{safe_name}` — `{cmd}`");
            } else {
                let omitted = pick_for(
                    locale,
                    "非法包名，已跳过命令生成",
                    "Invalid package name; command omitted",
                );
                let _ = writeln!(out, "- [ ] [{kind_lbl}] {safe_name} — {omitted}");
            }
        }
        if let Some(combined_cmd) = build_combined_brew_command(&auto_missing) {
            out.push('\n');
            out.push_str(pick_for(
                locale,
                "> 参考单行命令（执行前请核对第三方 Tap 安全性）：\n\n```bash\n",
                "> Reference one-line command (verify third-party taps before running):\n\n```bash\n",
            ));
            let _ = writeln!(out, "{combined_cmd}\n```");
        }
        out.push('\n');
    }

    let mut manual_missing: Vec<&BrewfileEntry> = entries
        .iter()
        .filter(|e| {
            !e.installed && matches!(e.kind, BrewfileEntryKind::Mas | BrewfileEntryKind::Manual)
        })
        .collect();
    manual_missing.sort_by(|a, b| {
        (a.kind as u8)
            .cmp(&(b.kind as u8))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    out.push_str(pick_for(
        locale,
        "## 需手动或 App Store 安装\n\n",
        "## Manual or App Store Install\n\n",
    ));
    if manual_missing.is_empty() {
        out.push_str(pick_for(
            locale,
            "无需要手动或从 App Store 安装的条目。\n\n",
            "No manual or App Store entries missing.\n\n",
        ));
    } else {
        for entry in &manual_missing {
            let kind_lbl = entry_kind_label(entry.kind, locale);
            let safe_name = sanitize_checklist_text(&entry.name);
            match (entry.kind, entry.mas_id) {
                (BrewfileEntryKind::Mas, Some(id)) => {
                    let _ = writeln!(
                        out,
                        "- [ ] [{kind_lbl}] {safe_name} (ID: {id} · `macappstore://apps.apple.com/app/id{id}`)"
                    );
                }
                _ => {
                    let _ = writeln!(out, "- [ ] [{kind_lbl}] {safe_name}");
                }
            }
        }
        out.push('\n');
    }

    let installed_entries: Vec<&BrewfileEntry> = entries.iter().filter(|e| e.installed).collect();
    out.push_str(&match locale {
        Locale::ZhHans => format!(
            "## 本机已安装（已就绪，{} 项）\n\n",
            installed_entries.len()
        ),
        Locale::En => format!(
            "## Installed Locally (Ready, {} items)\n\n",
            installed_entries.len()
        ),
    });
    if installed_entries.is_empty() {
        out.push_str(pick_for(locale, "无。\n", "None.\n"));
    } else {
        let summary_line = match locale {
            Locale::ZhHans => format!("展开查看 {} 项已就绪条目", installed_entries.len()),
            Locale::En => format!("Show {} installed entries", installed_entries.len()),
        };
        let _ = writeln!(out, "<details>\n<summary>{summary_line}</summary>\n");
        for entry in &installed_entries {
            let kind_lbl = entry_kind_label(entry.kind, locale);
            let safe_name = sanitize_checklist_text(&entry.name);
            let _ = writeln!(out, "- [x] [{kind_lbl}] `{safe_name}`");
        }
        out.push_str("\n</details>\n");
    }

    out
}

fn ensure_export_dir(dir: &Path, locale: Locale) -> Result<(), String> {
    if let Ok(meta) = std::fs::symlink_metadata(dir) {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(pick_for(
                locale,
                "导出目录无效或为符号链接",
                "Export directory is invalid or a symbolic link",
            )
            .into());
        }
        return Ok(());
    }
    std::fs::create_dir_all(dir).map_err(|e| {
        format!(
            "{}: {e}",
            pick_for(
                locale,
                "创建导出目录失败",
                "Failed to create export directory"
            )
        )
    })?;
    let meta = std::fs::symlink_metadata(dir).map_err(|e| {
        format!(
            "{}: {e}",
            pick_for(
                locale,
                "校验导出目录失败",
                "Failed to inspect export directory"
            )
        )
    })?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(pick_for(
            locale,
            "导出目录无效或为符号链接",
            "Export directory is invalid or a symbolic link",
        )
        .into());
    }
    Ok(())
}

fn export_migration_diff_markdown_to_dir_at(
    entries: &[BrewfileEntry],
    dir: &Path,
    locale: Locale,
    stamp: &str,
) -> Result<PathBuf, String> {
    ensure_export_dir(dir, locale)?;
    let content = format_migration_diff_markdown(entries, locale);
    let path = unique_export_path(dir, &format!("AppCycle-Migration-Diff-{stamp}"), "md");
    write_file_atomic_nofollow(&path, content.as_bytes(), 0o600)?;
    Ok(path)
}

/// 将换机迁移差异 Markdown 待办清单原子导出至指定目录（`0o600` 权限，拒绝符号链接）。
pub fn export_migration_diff_markdown_to_dir(
    entries: &[BrewfileEntry],
    dir: &Path,
    locale: Locale,
) -> Result<PathBuf, String> {
    let stamp = compact_local_timestamp_now();
    export_migration_diff_markdown_to_dir_at(entries, dir, locale, &stamp)
}

/// 将换机迁移差异 Markdown 待办清单原子导出至 `~/Downloads/AppCycle-Migration-Diff-<YYYYMMDD-HHMMSS>.md`。
pub fn export_migration_diff_markdown_to_downloads(
    entries: &[BrewfileEntry],
    locale: Locale,
) -> Result<PathBuf, String> {
    let downloads = home_dir()
        .map(|h| h.join("Downloads"))
        .ok_or_else(|| crate::i18n_core::err_no_home_dir(locale))?;
    export_migration_diff_markdown_to_dir(entries, &downloads, locale)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    fn entry(
        kind: BrewfileEntryKind,
        name: &str,
        mas_id: Option<u64>,
        installed: bool,
    ) -> BrewfileEntry {
        BrewfileEntry {
            kind,
            name: name.to_string(),
            mas_id,
            installed,
        }
    }

    #[test]
    fn summarize_migration_diff_counts_empty_installed_and_mixed_entries() {
        assert_eq!(
            summarize_migration_diff(&[]),
            MigrationDiffSummary::default()
        );

        let all_installed = vec![
            entry(BrewfileEntryKind::Tap, "homebrew/cask", None, true),
            entry(BrewfileEntryKind::Formula, "git", None, true),
            entry(BrewfileEntryKind::Cask, "raycast", None, true),
            entry(BrewfileEntryKind::Mas, "Xcode", Some(497799835), true),
            entry(BrewfileEntryKind::Manual, "Arc", None, true),
        ];
        assert_eq!(
            summarize_migration_diff(&all_installed),
            MigrationDiffSummary {
                total_count: 5,
                installed_count: 5,
                missing_total: 0,
                missing_auto_installable: 0,
                missing_manual_or_mas: 0,
                third_party_tap_count: 1,
            }
        );

        let mixed = vec![
            entry(BrewfileEntryKind::Tap, "oven-sh/bun", None, false),
            entry(BrewfileEntryKind::Formula, "oven-sh/bun/bun", None, false),
            entry(BrewfileEntryKind::Formula, "ripgrep", None, true),
            entry(BrewfileEntryKind::Cask, "ghostty", None, false),
            entry(BrewfileEntryKind::Mas, "Xcode", Some(497799835), false),
            entry(BrewfileEntryKind::Manual, "Figma", None, false),
            entry(BrewfileEntryKind::Manual, "Slack", None, true),
        ];
        assert_eq!(
            summarize_migration_diff(&mixed),
            MigrationDiffSummary {
                total_count: 7,
                installed_count: 2,
                missing_total: 5,
                missing_auto_installable: 3,
                missing_manual_or_mas: 2,
                third_party_tap_count: 2,
            }
        );
    }

    #[test]
    fn format_migration_diff_markdown_renders_bilingual_checklist_and_sanitizes() {
        let entries = vec![
            entry(BrewfileEntryKind::Tap, "oven-sh/bun", None, false),
            entry(BrewfileEntryKind::Formula, "ripgrep", None, false),
            entry(BrewfileEntryKind::Cask, "ghostty", None, false),
            entry(
                BrewfileEntryKind::Formula,
                "bad; rm -rf /\n\x1b[31m",
                None,
                false,
            ),
            entry(BrewfileEntryKind::Mas, "Xcode", Some(497799835), false),
            entry(
                BrewfileEntryKind::Manual,
                "Evil\x1b[31mApp\n`$(id)`|[link]",
                None,
                false,
            ),
            entry(BrewfileEntryKind::Formula, "git", None, true),
        ];

        let zh = format_migration_diff_markdown(&entries, Locale::ZhHans);
        assert!(zh.contains("# AppCycle 换机迁移差异待办清单"));
        assert!(zh.contains("总计条目：7"));
        assert!(zh.contains("本机已安装：1"));
        assert!(zh.contains("缺失可自动安装（Homebrew）：4"));
        assert!(zh.contains("缺失需手动 / App Store 安装：2"));
        assert!(zh.contains("- [ ]") && zh.contains("brew tap oven-sh/bun"));
        assert!(zh.contains("brew install ripgrep"));
        assert!(zh.contains("brew install --cask ghostty"));
        assert!(!zh.contains("brew install bad"));
        assert!(!zh.contains(';'));
        assert!(!zh.contains('\x1b'));
        assert!(!zh.contains("$(id)"));
        assert!(!zh.contains("|[link]"));
        assert!(zh.contains("Xcode"));
        assert!(zh.contains("497799835"));
        assert!(zh.contains("<details>"));
        assert!(zh.contains("- [x]") && zh.contains("git"));

        let en = format_migration_diff_markdown(&entries, Locale::En);
        assert!(en.contains("# AppCycle Migration Diff Checklist"));
        assert!(en.contains("Total entries: 7"));
        assert!(en.contains("Installed locally: 1"));
        assert!(en.contains("Missing (Auto-installable via Homebrew): 4"));
        assert!(en.contains("Missing (Manual / App Store): 2"));
        assert!(en.contains("- [ ]") && en.contains("brew install --cask ghostty"));
        assert!(en.contains("- [x]") && en.contains("git"));

        let empty_en = format_migration_diff_markdown(&[], Locale::En);
        assert!(empty_en.contains("Total entries: 0"));
        assert!(empty_en.contains("No imported entries to compare."));
    }

    #[test]
    fn export_migration_diff_markdown_to_dir_writes_0600_and_rejects_symlinks() {
        let base = std::env::temp_dir().join(format!(
            "appcycle-mig-report-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let out_dir = base.join("out");
        let entries = vec![entry(BrewfileEntryKind::Cask, "ghostty", None, false)];

        let path = export_migration_diff_markdown_to_dir(&entries, &out_dir, Locale::En)
            .expect("export to new dir should succeed");
        let fname = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
        assert!(fname.starts_with("AppCycle-Migration-Diff-"));
        assert!(fname.ends_with(".md"));

        let mode = std::fs::metadata(&path)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);

        let content = std::fs::read_to_string(&path).expect("read exported md");
        assert!(content.contains("brew install --cask ghostty"));

        let first = export_migration_diff_markdown_to_dir_at(
            &entries,
            &out_dir,
            Locale::En,
            "20261231-210000",
        )
        .expect("first export");
        let second_entries = vec![entry(BrewfileEntryKind::Formula, "ripgrep", None, false)];
        let second = export_migration_diff_markdown_to_dir_at(
            &second_entries,
            &out_dir,
            Locale::En,
            "20261231-210000",
        )
        .expect("second export");
        assert_eq!(
            first.file_name().and_then(|s| s.to_str()),
            Some("AppCycle-Migration-Diff-20261231-210000.md")
        );
        assert_eq!(
            second.file_name().and_then(|s| s.to_str()),
            Some("AppCycle-Migration-Diff-20261231-210000-2.md")
        );
        assert!(
            std::fs::read_to_string(&first)
                .expect("read first")
                .contains("ghostty")
        );
        assert!(
            std::fs::read_to_string(&second)
                .expect("read second")
                .contains("ripgrep")
        );

        let link_dir = base.join("link_out");
        symlink(&out_dir, &link_dir).expect("create symlink dir");
        assert!(export_migration_diff_markdown_to_dir(&entries, &link_dir, Locale::En).is_err());

        let _ = std::fs::remove_dir_all(&base);
    }
}
