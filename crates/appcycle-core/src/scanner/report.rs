use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::fs_utils::{home_dir, now_timestamp_label, write_file_atomic_nofollow};
use crate::i18n::{Locale, pick_for};
use crate::models::{AppEntry, Arch, deduped_total_bytes, format_size};
use crate::release_date::local_utc_offset_secs;
use crate::security_profile::AppSecurityProfile;

fn escape_md_cell(raw: &str) -> String {
    raw.replace('\r', "")
        .replace('\n', " ")
        .replace('|', "\\|")
        .trim()
        .to_string()
}

/// 将当前应用列表渲染为双语 Markdown 资产清单（含去重总占用、架构分布与表格安全转义）。
pub fn format_apps_inventory_markdown(
    apps: &[&AppEntry],
    scope_label: &str,
    loc: Locale,
) -> String {
    let ts = now_timestamp_label();
    let title = pick_for(loc, "# AppCycle 应用资产清单", "# AppCycle App Inventory");
    let scope = if scope_label.trim().is_empty() {
        pick_for(loc, "全部", "All").to_string()
    } else {
        escape_md_cell(scope_label)
    };

    let total_bytes = deduped_total_bytes(apps);
    let total_size = format_size(total_bytes);
    let arm_count = apps
        .iter()
        .filter(|a| !a.is_web_app() && a.arch == Arch::Arm64)
        .count();
    let universal_count = apps
        .iter()
        .filter(|a| !a.is_web_app() && a.arch == Arch::Universal)
        .count();
    let intel_count = apps
        .iter()
        .filter(|a| !a.is_web_app() && a.arch == Arch::Intel)
        .count();
    let web_count = apps.iter().filter(|a| a.is_web_app()).count();
    let running_count = apps.iter().filter(|a| a.running).count();
    let updatable_count = apps.iter().filter(|a| a.new_version.is_some()).count();

    let mut out = String::new();
    out.push_str(title);
    out.push_str("\n\n");
    match loc {
        Locale::ZhHans => {
            let web_part = if web_count > 0 {
                format!(" / Web {}", web_count)
            } else {
                String::new()
            };
            out.push_str(&format!(
                "> 生成时间：{} · 范围：{} · 共 {} 款应用 · 去重总占用 {} · 架构分布：Apple Silicon {} / Universal {} / Intel {}{} · 运行中 {} · 可更新 {}\n",
                ts,
                scope,
                apps.len(),
                total_size,
                arm_count,
                universal_count,
                intel_count,
                web_part,
                running_count,
                updatable_count,
            ));
        }
        Locale::En => {
            let noun = if apps.len() == 1 { "app" } else { "apps" };
            let web_part = if web_count > 0 {
                format!(" / Web {}", web_count)
            } else {
                String::new()
            };
            out.push_str(&format!(
                "> Generated at: {} · Scope: {} · {} {} · Deduped Total {} · Arch: Apple Silicon {} / Universal {} / Intel {}{} · Running {} · Updatable {}\n",
                ts,
                scope,
                apps.len(),
                noun,
                total_size,
                arm_count,
                universal_count,
                intel_count,
                web_part,
                running_count,
                updatable_count,
            ));
        }
    }

    if apps.is_empty() {
        out.push('\n');
        out.push_str(pick_for(
            loc,
            "当前筛选条件下暂无匹配的应用记录。",
            "No applications match the current scope.",
        ));
        out.push('\n');
        return out;
    }

    out.push('\n');
    out.push_str(pick_for(
        loc,
        "| 名称 | 版本 | Bundle ID | 架构 | 安装来源 | 总大小 | 最近打开 | 路径 |\n",
        "| Name | Version | Bundle ID | Architecture | Source | Total Size | Last Opened | Path |\n",
    ));
    out.push_str("| --- | --- | --- | --- | --- | --- | --- | --- |\n");

    for app in apps {
        let ver = match &app.new_version {
            Some(nv) => format!("{} → {}", app.version, nv),
            None => app.version.clone(),
        };
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
            escape_md_cell(&app.name),
            escape_md_cell(&ver),
            escape_md_cell(&app.bundle_id),
            escape_md_cell(app.arch_short_label_for(loc)),
            escape_md_cell(app.source_label_for(loc)),
            format_size(app.total_size_bytes()),
            escape_md_cell(&app.last_opened_label),
            escape_md_cell(&app.path),
        ));
    }

    out
}

fn escape_csv_cell(raw: &str) -> String {
    let neutralized = if raw
        .trim_start()
        .starts_with(['=', '+', '-', '@', '\t', '\r'])
    {
        format!("'{}", raw)
    } else {
        raw.to_string()
    };
    if neutralized.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", neutralized.replace('"', "\"\""))
    } else {
        neutralized
    }
}

/// 将当前应用列表格式化为符合 RFC 4180 且具备公式注入防护的 CSV 文本。
pub fn format_apps_inventory_csv(apps: &[&AppEntry], loc: Locale) -> String {
    let mut out = String::from(
        "Name,Version,Bundle ID,Architecture,Source,Total Bytes,Formatted Size,Running,Last Opened,Path\n",
    );
    for app in apps {
        let total_bytes = app.total_size_bytes();
        let row = [
            escape_csv_cell(&app.name),
            escape_csv_cell(&app.version),
            escape_csv_cell(&app.bundle_id),
            escape_csv_cell(app.arch_short_label_for(loc)),
            escape_csv_cell(app.source_label_for(loc)),
            total_bytes.to_string(),
            escape_csv_cell(&format_size(total_bytes)),
            if app.running { "true" } else { "false" }.to_string(),
            escape_csv_cell(&app.last_opened_label),
            escape_csv_cell(&app.path),
        ];
        out.push_str(&row.join(","));
        out.push('\n');
    }
    out
}

fn compact_local_timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let local = secs.saturating_add(local_utc_offset_secs());
    let days = local.div_euclid(86_400);
    let sec_of_day = local.rem_euclid(86_400) as u32;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let year = y + i64::from(month <= 2);
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        year,
        month,
        day,
        sec_of_day / 3600,
        (sec_of_day % 3600) / 60,
        sec_of_day % 60
    )
}

fn export_apps_inventory_csv_to_dir_at(
    apps: &[&AppEntry],
    dir: &Path,
    loc: Locale,
    stamp: &str,
) -> Result<PathBuf, String> {
    if let Ok(meta) = std::fs::symlink_metadata(dir) {
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(pick_for(
                loc,
                "导出目录无效或为符号链接",
                "Export directory is invalid or a symbolic link",
            )
            .into());
        }
    } else {
        std::fs::create_dir_all(dir).map_err(|e| {
            format!(
                "{}: {}",
                pick_for(loc, "创建导出目录失败", "Failed to create export directory"),
                e
            )
        })?;
        let meta = std::fs::symlink_metadata(dir).map_err(|e| {
            format!(
                "{}: {}",
                pick_for(
                    loc,
                    "校验导出目录失败",
                    "Failed to inspect export directory"
                ),
                e
            )
        })?;
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(pick_for(
                loc,
                "导出目录无效或为符号链接",
                "Export directory is invalid or a symbolic link",
            )
            .into());
        }
    }

    let csv = format_apps_inventory_csv(apps, loc);
    let path = dir.join(format!("AppCycle-Apps-{stamp}.csv"));
    write_file_atomic_nofollow(&path, csv.as_bytes(), 0o600)?;
    Ok(path)
}

/// 将当前应用列表以 RFC 4180 CSV 原子写入指定目录（Unix `0o600` 权限，拒绝符号链接）。
pub fn export_apps_inventory_csv_to_dir(
    apps: &[&AppEntry],
    dir: &Path,
    loc: Locale,
) -> Result<PathBuf, String> {
    let stamp = compact_local_timestamp();
    export_apps_inventory_csv_to_dir_at(apps, dir, loc, &stamp)
}

/// 将当前应用列表以 RFC 4180 CSV 原子导出至 `~/Downloads/AppCycle-Apps-<YYYYMMDD-HHMMSS>.csv`。
pub fn export_apps_inventory_csv_to_downloads(
    apps: &[&AppEntry],
    loc: Locale,
) -> Result<PathBuf, String> {
    let downloads = home_dir()
        .map(|h| h.join("Downloads"))
        .ok_or_else(|| crate::i18n_core::err_no_home_dir(loc))?;
    export_apps_inventory_csv_to_dir(apps, &downloads, loc)
}

fn clean_inline(raw: &str) -> String {
    raw.replace('\r', "").replace('\n', " ").trim().to_string()
}

fn push_kv(out: &mut String, loc: Locale, zh: &str, en: &str, val: &str) {
    let label = match loc {
        Locale::ZhHans => zh,
        Locale::En => en,
    };
    out.push_str(&format!("- {}: {}\n", label, val));
}

/// 格式化单应用结构化排障诊断 Markdown 卡片（含基础信息、磁盘拆分、扩展数与可选安全画像）。
pub fn format_app_diagnostics_markdown(
    app: &AppEntry,
    profile: Option<&AppSecurityProfile>,
    extension_count: usize,
    loc: Locale,
) -> String {
    let ts = now_timestamp_label();
    let app_name = clean_inline(&app.name);
    let mut out = format!(
        "# {} — {}\n\n> {}: {}\n\n## {}\n\n",
        app_name,
        pick_for(loc, "应用排障诊断卡片", "App Diagnostics"),
        pick_for(loc, "生成时间", "Generated at"),
        ts,
        pick_for(loc, "基础信息", "Overview"),
    );

    let mut ver_text = clean_inline(&app.version);
    if let Some(ref build) = app.build_version
        && !build.trim().is_empty()
        && build.trim() != app.version.trim()
    {
        ver_text.push_str(&format!(" (Build {})", clean_inline(build)));
    }
    if let Some(ref nv) = app.new_version {
        ver_text.push_str(&match loc {
            Locale::ZhHans => format!(" → 可更新至 {}", clean_inline(nv)),
            Locale::En => format!(" → {} available", clean_inline(nv)),
        });
    }

    let status_text = format!(
        "{} · {}: {}{}",
        if app.running {
            pick_for(loc, "运行中", "Running")
        } else {
            pick_for(loc, "未运行", "Idle")
        },
        pick_for(loc, "最近打开", "Last opened"),
        clean_inline(&app.last_opened_label),
        if app.protected {
            pick_for(loc, " · 系统保护", " · System Protected")
        } else {
            ""
        },
    );
    let bid_md = format!("`{}`", clean_inline(&app.bundle_id));
    let path_md = format!("`{}`", clean_inline(&app.path));
    let ext_text = match loc {
        Locale::ZhHans => format!("{} 项", extension_count),
        Locale::En => extension_count.to_string(),
    };

    for (zh, en, val) in [
        ("名称", "Name", app_name.as_str()),
        ("Bundle ID", "Bundle ID", bid_md.as_str()),
        ("版本", "Version", ver_text.as_str()),
        ("芯片架构", "Architecture", app.arch_label_for(loc)),
        ("安装来源", "Source", app.source_label_for(loc)),
        ("运行状态", "Status", status_text.as_str()),
        ("安装路径", "Path", path_md.as_str()),
        ("关联扩展", "Extensions", ext_text.as_str()),
    ] {
        push_kv(&mut out, loc, zh, en, val);
    }
    if let Some(ref feed) = app.sparkle_feed {
        push_kv(
            &mut out,
            loc,
            "Sparkle 更新源",
            "Sparkle Feed",
            &format!("`{}`", clean_inline(feed)),
        );
    }
    if let Some(ref url) = app.web_app_url {
        push_kv(
            &mut out,
            loc,
            "绑定网址",
            "Web App URL",
            &format!("`{}`", clean_inline(url)),
        );
    }

    let deduped = deduped_total_bytes(&[app]);
    let shared_cnt = app
        .residuals
        .iter()
        .filter(|r| !r.shared_with.is_empty())
        .count();
    out.push_str(&format!(
        "\n## {}\n\n",
        pick_for(loc, "磁盘占用拆分", "Storage Breakdown")
    ));
    let bin_sz = format_size(app.binary_size_bytes);
    let cache_sz = format_size(app.cache_size_bytes());
    let data_summary = match loc {
        Locale::ZhHans => format!(
            "{} 项（合计 {}{}）",
            app.residuals.len(),
            format_size(app.data_size_bytes()),
            if shared_cnt > 0 {
                format!("，其中 {} 项与同系应用共享", shared_cnt)
            } else {
                String::new()
            }
        ),
        Locale::En => format!(
            "{} {} (Total {}{})",
            app.residuals.len(),
            if app.residuals.len() == 1 {
                "item"
            } else {
                "items"
            },
            format_size(app.data_size_bytes()),
            if shared_cnt > 0 {
                format!(", {} shared", shared_cnt)
            } else {
                String::new()
            }
        ),
    };
    let deduped_sz = format_size(deduped);
    for (zh, en, val) in [
        ("应用本体", "App Binary", bin_sz.as_str()),
        ("缓存占用", "Caches", cache_sz.as_str()),
        ("关联残留", "Related Data", data_summary.as_str()),
        ("去重合计", "Deduped Total", deduped_sz.as_str()),
    ] {
        push_kv(&mut out, loc, zh, en, val);
    }

    if !app.residuals.is_empty() {
        out.push('\n');
        let limit = 20usize;
        for r in app.residuals.iter().take(limit) {
            let mut tags = Vec::new();
            if r.is_cache {
                tags.push(pick_for(loc, "缓存", "Cache").to_string());
            }
            if !r.shared_with.is_empty() {
                tags.push(match loc {
                    Locale::ZhHans => format!("共享: {}", r.shared_with.join("、")),
                    Locale::En => format!("Shared: {}", r.shared_with.join(", ")),
                });
            }
            let tag_str = if tags.is_empty() {
                String::new()
            } else {
                format!(" [{}]", tags.join(" · "))
            };
            out.push_str(&format!(
                "  - [{}] {} — `{}`{}\n",
                clean_inline(&r.category),
                format_size(r.size_bytes),
                clean_inline(&r.path),
                tag_str
            ));
        }
        if app.residuals.len() > limit {
            let extra = app.residuals.len() - limit;
            out.push_str(&match loc {
                Locale::ZhHans => format!("  - … 其余 {} 项已省略\n", extra),
                Locale::En => format!("  - … {} more item(s) omitted\n", extra),
            });
        }
    }

    out.push_str(&format!(
        "\n## {}\n\n",
        pick_for(loc, "安全画像与隐私状态", "Security Profile")
    ));
    match profile {
        Some(prof) => {
            let auth = if prof.authority.trim().is_empty() {
                clean_inline(&app.signed_by)
            } else {
                clean_inline(&prof.authority)
            };
            let team = if prof.team_id.trim().is_empty() {
                "—".to_string()
            } else {
                format!("`{}`", clean_inline(&prof.team_id))
            };
            let notarized = clean_inline(&prof.notarized_status);
            let enabled_label = |flag: bool| {
                if flag {
                    pick_for(loc, "已启用", "Enabled")
                } else {
                    pick_for(loc, "未启用", "Disabled")
                }
            };
            let sys_ext = if prof.has_system_extension {
                pick_for(loc, "包含", "Yes")
            } else {
                pick_for(loc, "无", "No")
            };
            let ent_text = if prof.sensitive_entitlements.is_empty() {
                pick_for(loc, "无", "None").to_string()
            } else {
                prof.sensitive_entitlements
                    .iter()
                    .map(|s| format!("`{}`", clean_inline(s)))
                    .collect::<Vec<_>>()
                    .join(" · ")
            };
            for (zh, en, val) in [
                ("签名主体", "Authority", auth.as_str()),
                ("Team ID", "Team ID", team.as_str()),
                ("公证状态", "Notarization", notarized.as_str()),
                (
                    "Hardened Runtime",
                    "Hardened Runtime",
                    enabled_label(prof.hardened_runtime),
                ),
                ("App Sandbox", "App Sandbox", enabled_label(prof.sandboxed)),
                ("系统/网络扩展", "System/Network Extension", sys_ext),
                ("敏感权限声明", "Sensitive Entitlements", ent_text.as_str()),
            ] {
                push_kv(&mut out, loc, zh, en, val);
            }
        }
        None => {
            push_kv(
                &mut out,
                loc,
                "基础签名信息",
                "Basic Signature",
                &clean_inline(&app.signed_by),
            );
            push_kv(
                &mut out,
                loc,
                "深度画像",
                "Deep Profile",
                pick_for(
                    loc,
                    "尚未运行深度核验（可在应用详情安全画像卡片点击「深度核验公证与权限」获取公证、Team ID 与敏感权限）",
                    "Not yet inspected (click \"Inspect Notarization\" in the Security Profile card for notarization, Team ID, and entitlements)",
                ),
            );
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{AppSource, Arch, ResidualFile};

    fn sample_app(
        id: usize,
        name: &str,
        bundle_id: &str,
        arch: Arch,
        binary_size_bytes: u64,
    ) -> AppEntry {
        AppEntry {
            id,
            name: name.into(),
            icon_text: "AP".into(),
            icon_color: 0x2563eb,
            icon_png_path: None,
            bundle_id: bundle_id.into(),
            version: "1.2.3".into(),
            build_version: Some("123".into()),
            new_version: None,
            sparkle_feed: None,
            source: AppSource::Homebrew,
            arch,
            signed_by: "Developer ID".into(),
            path: format!("/Applications/{}.app", name),
            binary_size_bytes,
            last_opened_days: 3,
            last_opened_label: "3 days ago".into(),
            running: false,
            protected: false,
            web_app_url: None,
            residuals: Vec::new(),
        }
    }

    #[test]
    fn format_apps_inventory_markdown_summarizes_deduped_size_and_escapes_table_cells() {
        let empty_md = format_apps_inventory_markdown(&[], "全部", Locale::ZhHans);
        assert!(empty_md.contains("共 0 款应用"));
        assert!(empty_md.contains("暂无匹配的应用记录"));

        let shared = ResidualFile {
            id: 1,
            category: "Application Support".into(),
            path: "~/Library/Application Support/SharedSuite".into(),
            size_bytes: 512 * 1024,
            is_cache: false,
            selected: false,
            shared_with: vec!["Beta".into()],
        };
        let mut app1 = sample_app(
            1,
            "Alpha | Pro\nSuite",
            "com.example.alpha",
            Arch::Arm64,
            1024 * 1024,
        );
        app1.running = true;
        app1.new_version = Some("1.3.0".into());
        app1.residuals = vec![shared.clone()];

        let mut app2 = sample_app(2, "Beta", "com.example.beta", Arch::Intel, 2 * 1024 * 1024);
        app2.residuals = vec![shared];

        let refs = [&app1, &app2];
        let md_zh = format_apps_inventory_markdown(&refs, "全部", Locale::ZhHans);
        assert!(md_zh.contains("共 2 款应用"));
        assert!(md_zh.contains("3.5 MB")); // 1MB + 2MB + deduped 0.5MB = 3.5MB
        assert!(md_zh.contains("Apple Silicon 1"));
        assert!(md_zh.contains("Intel 1"));
        assert!(md_zh.contains("Alpha \\| Pro Suite"));
        assert!(!md_zh.contains("| Alpha | Pro"));
        assert!(md_zh.contains("1.2.3 → 1.3.0"));

        let md_en = format_apps_inventory_markdown(&refs, "All", Locale::En);
        assert!(md_en.contains("2 apps"));
        assert!(md_en.contains("3.5 MB"));
        assert!(md_en.contains("Running 1"));
        assert!(md_en.contains("Updatable 1"));
    }

    #[test]
    fn format_apps_inventory_csv_applies_rfc4180_quoting_and_formula_injection_defense() {
        let empty_csv = format_apps_inventory_csv(&[], Locale::En);
        assert_eq!(empty_csv.lines().count(), 1);

        let mut evil = sample_app(
            1,
            "=CMD|'/C calc'!A0, \"Quoted\"\nLine",
            "+com.evil.app",
            Arch::Universal,
            2048,
        );
        evil.running = true;
        let mut minus_app = sample_app(2, "-MinusApp", "@at.bundle", Arch::Arm64, 1024);
        minus_app.last_opened_label = "Today, 10:00".into();

        let csv = format_apps_inventory_csv(&[&evil, &minus_app], Locale::En);
        let lines: Vec<&str> = csv.lines().collect();
        assert_eq!(
            lines[0],
            "Name,Version,Bundle ID,Architecture,Source,Total Bytes,Formatted Size,Running,Last Opened,Path"
        );
        // 第 1 条记录含换行，因此整段被 RFC 4180 引号包裹且公式前缀被单引号中和
        assert!(csv.contains("\"'=CMD|'/C calc'!A0, \"\"Quoted\"\"\nLine\""));
        assert!(csv.contains("'+com.evil.app"));
        assert!(csv.contains("'-MinusApp"));
        assert!(csv.contains("'@at.bundle"));
        assert!(csv.contains("\"Today, 10:00\""));
        assert!(csv.contains(",2048,2 KB,true,"));
        assert!(csv.contains(",1024,1 KB,false,"));
    }

    #[test]
    fn export_apps_inventory_csv_to_dir_writes_0600_and_rejects_symlinks() {
        use std::os::unix::fs::PermissionsExt;

        let base =
            std::env::temp_dir().join(format!("appcycle_report_csv_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let export_dir = base.join("exports");

        let app = sample_app(1, "Sample App", "com.example.sample", Arch::Arm64, 4096);
        let out_path = export_apps_inventory_csv_to_dir(&[&app], &export_dir, Locale::En).unwrap();
        let fname = out_path.file_name().unwrap().to_str().unwrap();
        assert!(fname.starts_with("AppCycle-Apps-"));
        assert!(fname.ends_with(".csv"));

        let meta = std::fs::metadata(&out_path).unwrap();
        assert_eq!(meta.permissions().mode() & 0o777, 0o600);

        let content = std::fs::read_to_string(&out_path).unwrap();
        assert!(content.contains("Sample App,1.2.3,com.example.sample"));

        // 拒绝符号链接目录
        let sym_dir = base.join("sym_dir");
        std::os::unix::fs::symlink(&export_dir, &sym_dir).unwrap();
        assert!(export_apps_inventory_csv_to_dir(&[&app], &sym_dir, Locale::En).is_err());

        // 拒绝符号链接目标文件
        let target_real = base.join("real.csv");
        std::fs::write(&target_real, b"keep").unwrap();
        let sym_file = export_dir.join("AppCycle-Apps-20990101-000000.csv");
        std::os::unix::fs::symlink(&target_real, &sym_file).unwrap();
        assert!(
            export_apps_inventory_csv_to_dir_at(
                &[&app],
                &export_dir,
                Locale::En,
                "20990101-000000",
            )
            .is_err()
        );
        assert_eq!(std::fs::read_to_string(&target_real).unwrap(), "keep");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn format_app_diagnostics_markdown_covers_with_and_without_security_profile() {
        let mut app = sample_app(
            1,
            "DiagApp",
            "com.example.diag",
            Arch::Universal,
            10 * 1024 * 1024,
        );
        app.running = true;
        app.new_version = Some("2.0.0".into());
        app.residuals = vec![
            ResidualFile {
                id: 10,
                category: "Caches".into(),
                path: "~/Library/Caches/com.example.diag".into(),
                size_bytes: 2 * 1024 * 1024,
                is_cache: true,
                selected: true,
                shared_with: vec![],
            },
            ResidualFile {
                id: 11,
                category: "Application Support".into(),
                path: "~/Library/Application Support/DiagApp".into(),
                size_bytes: 3 * 1024 * 1024,
                is_cache: false,
                selected: true,
                shared_with: vec!["Helper".into()],
            },
        ];

        let no_prof_zh = format_app_diagnostics_markdown(&app, None, 2, Locale::ZhHans);
        assert!(no_prof_zh.contains("DiagApp"));
        assert!(no_prof_zh.contains("com.example.diag"));
        assert!(no_prof_zh.contains("10.0 MB"));
        assert!(no_prof_zh.contains("2.0 MB"));
        assert!(no_prof_zh.contains("5.0 MB"));
        assert!(no_prof_zh.contains("15.0 MB"));
        assert!(no_prof_zh.contains("2"));
        assert!(no_prof_zh.contains("运行中"));
        assert!(no_prof_zh.contains("未运行深度"));

        let prof = AppSecurityProfile {
            bundle_id: "com.example.diag".into(),
            team_id: "ABCDE12345".into(),
            authority: "Developer ID Application: Example Inc (ABCDE12345)".into(),
            notarized_status: "Notarized (Gatekeeper Pass)".into(),
            notarized_ok: true,
            hardened_runtime: true,
            sandboxed: false,
            has_system_extension: true,
            sensitive_entitlements: vec!["com.apple.security.cs.allow-jit".into()],
        };
        let with_prof_en = format_app_diagnostics_markdown(&app, Some(&prof), 2, Locale::En);
        assert!(with_prof_en.contains("ABCDE12345"));
        assert!(with_prof_en.contains("Notarized (Gatekeeper Pass)"));
        assert!(with_prof_en.contains("Hardened Runtime"));
        assert!(with_prof_en.contains("com.apple.security.cs.allow-jit"));
        assert!(with_prof_en.contains("Extensions: 2"));
        assert!(with_prof_en.contains("Running"));
    }
}
