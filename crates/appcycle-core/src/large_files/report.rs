use std::path::{Path, PathBuf};

use crate::fs_utils::{
    compact_local_timestamp_now, escape_markdown_cell, home_dir, write_unique_export,
};
use crate::i18n::{Locale, pick_for};
use crate::large_files::{LargeFileIdentities, LargeFileItem, LargeFilesReport};

const TABLE_LIMIT: usize = 100;

/// 生成大文件雷达双语 Markdown 清单（包含扫描范围、最小阈值、当前命中文件数与总占用，以及 Top 100 表格）。
pub fn format_large_files_markdown(
    report: &LargeFilesReport,
    visible_items: &[LargeFileItem],
    loc: Locale,
) -> String {
    // CLI 在扫描阶段已按文件身份去重。没有现场身份的任意子集只能逐项计量。
    let complete = !visible_items.is_empty()
        && visible_items.len() == report.items.len()
        && visible_items
            .iter()
            .zip(&report.items)
            .all(|(a, b)| a.abs_path == b.abs_path && a.size_bytes == b.size_bytes);
    let total = if complete {
        report.total_bytes
    } else {
        path_bytes(visible_items)
    };
    render_markdown(report, visible_items, total, loc)
}

pub fn format_visible_markdown(
    report: &LargeFilesReport,
    visible_items: &[LargeFileItem],
    identities: &LargeFileIdentities,
    loc: Locale,
) -> String {
    let total = identities.visible_bytes(visible_items);
    render_markdown(report, visible_items, total, loc)
}

fn path_bytes(items: &[LargeFileItem]) -> u64 {
    items
        .iter()
        .map(|i| i.size_bytes)
        .fold(0u64, u64::saturating_add)
}

fn render_markdown(
    report: &LargeFilesReport,
    visible_items: &[LargeFileItem],
    visible_total_bytes: u64,
    loc: Locale,
) -> String {
    let mut out = String::new();
    out.push_str(pick_for(
        loc,
        "# AppCycle 大文件雷达清单\n\n",
        "# AppCycle Large Files Radar Report\n\n",
    ));

    let roots_display = if report.roots.is_empty() {
        pick_for(loc, "默认个人目录", "Default personal folders").to_string()
    } else {
        report
            .roots
            .iter()
            .map(|r| escape_markdown_cell(r))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let threshold_display = if report.min_bytes == 0 {
        "0 B".to_string()
    } else {
        crate::format_size(report.min_bytes)
    };
    let visible_total_display = crate::format_size(visible_total_bytes);

    match loc {
        Locale::ZhHans => {
            out.push_str(&format!(
                "- 扫描范围：`{roots_display}`\n- 最小阈值：{threshold_display}\n- 当前命中文件数：{}\n- 命中文件总占用：{visible_total_display}\n\n",
                visible_items.len()
            ));
        }
        Locale::En => {
            out.push_str(&format!(
                "- Scan scope: `{roots_display}`\n- Minimum threshold: {threshold_display}\n- Matching files: {}\n- Total physical size: {visible_total_display}\n\n",
                visible_items.len()
            ));
        }
    }

    if visible_total_bytes < path_bytes(visible_items) {
        out.push_str(pick_for(
            loc,
            "硬链接只计一次占用，每条路径仍显示完整文件大小。\n\n",
            "Hard links count once toward the total. Each path shows the full file size.\n\n",
        ));
    }
    if visible_items.len() > TABLE_LIMIT {
        out.push_str(pick_for(
            loc,
            "合计涵盖所有命中项，下表仅列出前 100 项。\n\n",
            "Totals cover all matches. The table shows the first 100.\n\n",
        ));
    }
    if visible_items.is_empty() {
        out.push_str(pick_for(
            loc,
            "当前筛选条件下暂无符合条件的大文件。\n",
            "No large files match the current filter criteria.\n",
        ));
        return out;
    }

    out.push_str(pick_for(
        loc,
        "| # | 文件名 | 分类 | 最后修改年限 | 物理大小 | 路径 |\n| --- | --- | --- | --- | --- | --- |\n",
        "| # | File | Category | Age | Physical Size | Path |\n| --- | --- | --- | --- | --- | --- |\n",
    ));
    for (idx, item) in visible_items.iter().take(TABLE_LIMIT).enumerate() {
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | `{}` |\n",
            idx + 1,
            escape_markdown_cell(&item.name),
            escape_markdown_cell(item.kind.label_for(loc)),
            escape_markdown_cell(&item.age_label),
            crate::format_size(item.size_bytes),
            escape_markdown_cell(&item.path),
        ));
    }
    out
}

fn export_large_files_markdown_to_dir_at(
    report: &LargeFilesReport,
    visible_items: &[LargeFileItem],
    dir: &Path,
    loc: Locale,
    stamp: &str,
) -> Result<PathBuf, String> {
    let content = format_large_files_markdown(report, visible_items, loc);
    write_markdown(&content, dir, loc, stamp)
}

fn write_markdown(content: &str, dir: &Path, loc: Locale, stamp: &str) -> Result<PathBuf, String> {
    if std::fs::symlink_metadata(dir).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) {
        std::fs::create_dir_all(dir).map_err(|e| {
            crate::i18n_core::fmt1(
                loc,
                "创建导出目录失败：",
                "Failed to create export directory: ",
                e,
            )
        })?;
    }
    let stem = format!("AppCycle-LargeFiles-{stamp}");
    write_unique_export(dir, &stem, "md", content.as_bytes())
}

/// 将大文件雷达 Markdown 清单原子导出至指定目录（`0o600` 权限，拒绝符号链接）。
pub fn export_large_files_markdown_to_dir(
    report: &LargeFilesReport,
    visible_items: &[LargeFileItem],
    dir: &Path,
    loc: Locale,
) -> Result<PathBuf, String> {
    let stamp = compact_local_timestamp_now();
    export_large_files_markdown_to_dir_at(report, visible_items, dir, loc, &stamp)
}

/// 将大文件雷达 Markdown 清单导出至用户 `~/Downloads` 目录。
pub fn export_large_files_markdown_to_downloads(
    report: &LargeFilesReport,
    visible_items: &[LargeFileItem],
    identities: &LargeFileIdentities,
    loc: Locale,
) -> Result<PathBuf, String> {
    let downloads = home_dir()
        .map(|h| h.join("Downloads"))
        .ok_or_else(|| crate::i18n_core::err_no_home_dir(loc))?;
    let content = format_visible_markdown(report, visible_items, identities, loc);
    write_markdown(&content, &downloads, loc, &compact_local_timestamp_now())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::large_files::LargeFileKind;

    fn sample_item(idx: usize, name: &str, kind: LargeFileKind, size: u64) -> LargeFileItem {
        LargeFileItem {
            id: idx + 1,
            name: name.into(),
            path: format!("~/Models/{name}"),
            abs_path: format!("/Users/demo/Models/{name}"),
            kind,
            size_bytes: size,
            age_days: 200,
            age_label: "6 个月前".into(),
            selected: false,
        }
    }

    #[test]
    fn hard_links_keep_each_path_but_count_only_once_in_an_export() {
        use crate::large_files::folders::aggregate_large_file_folders;
        use crate::large_files::scan_large_files_for_removal;
        use std::fs;

        let root = crate::update_verify::create_secure_temp_dir("large-report").expect("dir");
        let sub = root.join("other");
        fs::create_dir(&sub).expect("subfolder");
        let path = root.join("one.zip");
        let alias = sub.join("alias.zip");
        fs::write(&path, vec![1; 256 * 1024]).expect("file");
        fs::hard_link(&path, &alias).expect("alias");
        fs::write(root.join("different.zip"), vec![2; 256 * 1024]).expect("independent");
        let (report, ids) = scan_large_files_for_removal(Some(&root), 0, 10).expect("scan");
        let bytes = report.items[0].size_bytes;
        assert_eq!(report.items.len(), 3);
        assert_eq!(report.total_bytes, bytes * 2);
        assert!(report.items.iter().all(|file| file.size_bytes == bytes));
        let folders = ids.folder_allocations(&report.items);
        let totals = aggregate_large_file_folders(&folders, 5);
        assert_eq!(totals.len(), 2);
        assert_eq!(totals.iter().map(|s| s.file_count).sum::<usize>(), 3);
        assert_eq!(totals.iter().map(|s| s.total_bytes).sum::<u64>(), bytes * 2);
        let shared: u64 = totals
            .iter()
            .map(|spot| ids.counted_elsewhere(&report.items, spot))
            .sum();
        assert_eq!(shared, bytes);
        assert!(report.items.iter().all(|file| file.size_bytes == bytes));

        // 导出使用原始扫描身份，哪怕磁盘上的别名在此期间被替换。
        fs::remove_file(&alias).expect("unlink test alias");
        fs::write(&alias, b"replacement").expect("replace");
        let cli = format_large_files_markdown(&report, &report.items, Locale::En);
        let ui = format_visible_markdown(&report, &report.items, &ids, Locale::En);
        assert_eq!(ui, cli);
        assert!(cli.contains("Hard links count once"));
        assert!(cli.contains(&format!(
            "Total physical size: {}",
            crate::format_size(bytes * 2)
        )));
        assert!(cli.contains("alias.zip") && cli.contains("one.zip"));
        let linked: Vec<_> = report
            .items
            .iter()
            .filter(|item| ids.is_hard_link(&item.abs_path))
            .cloned()
            .collect();
        assert_eq!(linked.len(), 2);
        for slice in [linked.as_slice(), &linked[..1], &linked[1..]] {
            let md = format_visible_markdown(&report, slice, &ids, Locale::ZhHans);
            assert!(md.contains(&format!("命中文件总占用：{}", crate::format_size(bytes))));
        }
        let empty = format_visible_markdown(&report, &[], &ids, Locale::En);
        assert!(empty.contains("Total physical size: 0 B"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn format_large_files_markdown_renders_bilingual_table_escapes_pipes_and_caps_100() {
        let report = LargeFilesReport {
            roots: vec!["~/Models|Local".into()],
            min_bytes: 100 * 1024 * 1024,
            scanned_files: 120,
            truncated: false,
            total_bytes: 999,
            items: Vec::new(),
            ..Default::default()
        };

        let zh_empty = format_large_files_markdown(&report, &[], Locale::ZhHans);
        assert!(zh_empty.contains("~/Models\\|Local"));
        assert!(zh_empty.contains("当前命中文件数：0"));
        assert!(!zh_empty.contains("| # | 文件名 |"));

        let en_empty = format_large_files_markdown(&report, &[], Locale::En);
        assert!(en_empty.contains("Matching files: 0"));
        assert!(!en_empty.contains("| # | File |"));

        let mut visible = Vec::new();
        for i in 0..105 {
            let name = if i == 0 {
                "qwen|7b.gguf".to_string()
            } else {
                format!("shard-{i:03}.safetensors")
            };
            let size = if i == 0 { 1024 } else { 10 };
            visible.push(sample_item(i, &name, LargeFileKind::AiModel, size));
        }

        let zh = format_large_files_markdown(&report, &visible, Locale::ZhHans);
        assert!(zh.contains("| # | 文件名 | 分类 | 最后修改年限 | 物理大小 | 路径 |"));
        assert!(zh.contains("| 1 | qwen\\|7b.gguf | 模型权重 |"));
        assert!(zh.contains("当前命中文件数：105"));
        assert!(zh.contains("下表仅列出前 100 项"));
        assert!(zh.contains("| 100 |"));
        assert!(!zh.contains("| 101 |"));

        let en = format_large_files_markdown(&report, &visible, Locale::En);
        assert!(en.contains("| # | File | Category | Age | Physical Size | Path |"));
        assert!(en.contains("| 1 | qwen\\|7b.gguf | AI Model |"));
        assert!(en.contains("Matching files: 105"));
        assert!(en.contains("The table shows the first 100"));
        assert!(en.contains("| 100 |"));
        assert!(!en.contains("| 101 |"));
    }

    #[test]
    fn simultaneous_exports_keep_both_private_reports() {
        let dir = crate::update_verify::create_secure_temp_dir("large-pair").expect("dir");
        let save = |s: &str| write_markdown(s, &dir, Locale::En, "20270101-120000");
        let (first, second) = std::thread::scope(|scope| {
            let job = scope.spawn(|| save("first"));
            let second = save("second").expect("second");
            (job.join().expect("join").expect("first"), second)
        });
        assert_ne!(first, second);
        assert_eq!(std::fs::read_to_string(first).expect("first"), "first");
        assert_eq!(std::fs::read_to_string(second).expect("second"), "second");
        assert_eq!(std::fs::read_dir(&dir).expect("folder").count(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn export_large_files_markdown_to_dir_writes_0600_and_rejects_symlinks() {
        use std::os::unix::fs::symlink;

        let base = crate::update_verify::create_secure_temp_dir("appcycle-lf-export")
            .expect("create temp dir");
        let export_dir = base.join("out");
        let item = sample_item(0, "llama3.gguf", LargeFileKind::AiModel, 4096);
        let report = LargeFilesReport {
            roots: vec!["~/.ollama".into()],
            min_bytes: 50 * 1024 * 1024,
            scanned_files: 1,
            truncated: false,
            total_bytes: 4096,
            items: vec![item.clone()],
            ..Default::default()
        };

        let out_path = export_large_files_markdown_to_dir(
            &report,
            std::slice::from_ref(&item),
            &export_dir,
            Locale::ZhHans,
        )
        .expect("export markdown");
        let fname = out_path
            .file_name()
            .and_then(|n| n.to_str())
            .expect("filename");
        assert!(fname.starts_with("AppCycle-LargeFiles-"));
        assert!(fname.ends_with(".md"));
        assert_eq!(fname.len(), "AppCycle-LargeFiles-YYYYMMDD-HHMMSS.md".len());

        let content = std::fs::read_to_string(&out_path).expect("read exported markdown");
        assert!(content.contains("llama3.gguf"));
        assert!(content.contains("模型权重"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&out_path)
                .expect("metadata")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o600);
        }

        // Reject symlink directory
        let real_dir = base.join("real-dir");
        std::fs::create_dir_all(&real_dir).expect("create real dir");
        let sym_dir = base.join("sym-dir");
        symlink(&real_dir, &sym_dir).expect("symlink dir");
        assert!(
            export_large_files_markdown_to_dir(
                &report,
                std::slice::from_ref(&item),
                &sym_dir,
                Locale::En,
            )
            .is_err()
        );

        // Existing symlink target file is skipped to -2.md without touching victim
        let victim = base.join("victim.md");
        std::fs::write(&victim, "untouched").expect("write victim");
        let sym_file = export_dir.join("AppCycle-LargeFiles-20261231-120000.md");
        symlink(&victim, &sym_file).expect("symlink file");
        let dedup_path = export_large_files_markdown_to_dir_at(
            &report,
            std::slice::from_ref(&item),
            &export_dir,
            Locale::En,
            "20261231-120000",
        )
        .expect("export skips symlink and writes -2.md");
        assert_eq!(
            dedup_path.file_name().and_then(|n| n.to_str()),
            Some("AppCycle-LargeFiles-20261231-120000-2.md")
        );
        assert_eq!(
            std::fs::read_to_string(&victim).expect("read victim"),
            "untouched"
        );

        // Same-second repeated export creates -2.md without overwriting first file
        let first_path = export_large_files_markdown_to_dir_at(
            &report,
            std::slice::from_ref(&item),
            &export_dir,
            Locale::ZhHans,
            "20261231-120001",
        )
        .expect("first export");
        assert_eq!(
            first_path.file_name().and_then(|n| n.to_str()),
            Some("AppCycle-LargeFiles-20261231-120001.md")
        );
        let second_item = sample_item(1, "mistral.gguf", LargeFileKind::AiModel, 8192);
        let second_path = export_large_files_markdown_to_dir_at(
            &report,
            std::slice::from_ref(&second_item),
            &export_dir,
            Locale::En,
            "20261231-120001",
        )
        .expect("second same-second export");
        assert_eq!(
            second_path.file_name().and_then(|n| n.to_str()),
            Some("AppCycle-LargeFiles-20261231-120001-2.md")
        );
        assert!(
            std::fs::read_to_string(&first_path)
                .expect("read first")
                .contains("llama3.gguf")
        );
        assert!(
            std::fs::read_to_string(&second_path)
                .expect("read second")
                .contains("mistral.gguf")
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn custom_dir_scan_supports_hidden_root_and_rejects_invalid_or_protected() {
        use crate::large_files::{remove_large_files, scan_large_files_in_custom_dir};
        use std::os::unix::fs::symlink;

        let base = crate::update_verify::create_secure_temp_dir("appcycle-lf-custom")
            .expect("create temp dir");
        let hidden_root = base.join(".ollama");
        let model_file = hidden_root.join("models/qwen.gguf");
        let outside_file = base.join("outside.gguf");
        let hidden_sub = hidden_root.join(".hidden_sub/skip.gguf");
        std::fs::create_dir_all(model_file.parent().expect("parent")).expect("mkdirs");
        std::fs::create_dir_all(hidden_sub.parent().expect("parent")).expect("mkdirs");
        std::fs::write(&model_file, vec![b'x'; 2 * 1024 * 1024]).expect("write model");
        std::fs::write(&outside_file, vec![b'x'; 2 * 1024 * 1024]).expect("write outside");
        std::fs::write(&hidden_sub, vec![b'x'; 2 * 1024 * 1024]).expect("write hidden_sub");

        let report = scan_large_files_in_custom_dir(&hidden_root, 1, 50).expect("scan hidden root");
        assert_eq!(report.items.len(), 1);
        assert_eq!(report.items[0].name, "qwen.gguf");
        assert_eq!(report.items[0].kind, LargeFileKind::AiModel);

        let md = format_large_files_markdown(&report, &report.items, Locale::En);
        assert!(md.contains("qwen.gguf"));
        assert!(md.contains("AI Model"));

        // Confinement: allow inside hidden_root, refuse outside_file
        let rm_out = remove_large_files(
            &[outside_file.to_string_lossy().to_string()],
            std::slice::from_ref(&hidden_root),
            false,
        );
        assert_eq!(rm_out.removed, 0);
        assert_eq!(rm_out.errors.len(), 1);
        assert!(outside_file.exists());

        let rm_in = remove_large_files(
            &[model_file.to_string_lossy().to_string()],
            std::slice::from_ref(&hidden_root),
            false,
        );
        assert_eq!(rm_in.removed, 1);
        assert!(!model_file.exists());

        // Reject missing, regular file, symlink dir, and protected path
        assert!(scan_large_files_in_custom_dir(&base.join("missing"), 1, 20).is_err());
        assert!(scan_large_files_in_custom_dir(&outside_file, 1, 20).is_err());
        let sym_dir = base.join("sym-dir");
        symlink(&hidden_root, &sym_dir).expect("symlink dir");
        assert!(scan_large_files_in_custom_dir(&sym_dir, 1, 20).is_err());
        assert!(scan_large_files_in_custom_dir(Path::new("/etc"), 1, 20).is_err());

        let _ = std::fs::remove_dir_all(&base);
    }
}
