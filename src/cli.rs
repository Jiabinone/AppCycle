use std::process::ExitCode;

use appcycle_core::adopt::find_adoptable_casks;
use appcycle_core::brew_manage::{inspect_brew_inventory, run_brew_autoremove, run_brew_cleanup};
use appcycle_core::default_apps::scan_default_app_slots;
use appcycle_core::extensions::scan_all_extensions;
use appcycle_core::homebrew::export_apps_json;
use appcycle_core::migration::build_migration_preview;
use appcycle_core::project_purge::{
    PurgeApplyReport, clean_purge_artifacts, default_purge_roots, scan_project_artifacts,
};
use appcycle_core::rollback::list_all_rollbacks;
use appcycle_core::space_lens::scan_space_directory;
use appcycle_core::{
    AppSettings, deduped_total_bytes, format_size, scan_local_full,
    scan_updates_for_apps_full_with_progress, serialize_pretty_json,
};

fn print_help() {
    println!(
        "\
AppCycle v{} — macOS 原生应用全生命周期管理 CLI

用法:
  appcycle                           启动图形界面
  appcycle scan [--json]             扫描本机应用、清理项与自启动状态
  appcycle updates [--json] [--toolchain]
                                     检测全部可用更新（可选含多语言开发工具链）
  appcycle adopt [--json]            检测可安全接管到 Homebrew 的手动应用
  appcycle purge [--days N] [--apply] [--yes] [--json]
                                     扫描项目构建产物（默认仅预览，加 --apply 清理；--days 0 或永久模式需加 --yes）
  appcycle export brewfile|json      导出换机 Brewfile 或完整应用清单 JSON
  appcycle brew [inventory|autoremove|cleanup]
                                     查看 Homebrew 全景或执行孤儿依赖/缓存清理
  appcycle extensions [--json]       列出系统扩展、App 插件与浏览器扩展
  appcycle space [PATH] [--json]     分析指定目录真实物理空间占比（默认 ~）
  appcycle rollbacks [--json]        列出所有 APFS 更新前快照
  appcycle defaults [--json]         查看常用文件类型与协议默认打开方式
  appcycle --version                 输出版本号
",
        env!("CARGO_PKG_VERSION")
    );
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn is_macos_psn_arg(arg: &str) -> bool {
    arg.starts_with("-psn_")
}

/// 严格校验子命令选项：显式拦截未知 `-*` 选项，防止拼写错误静默退回默认值。
fn validate_flags(
    args: &[String],
    allowed_bool_flags: &[&str],
    allowed_value_flags: &[&str],
) -> Result<(), String> {
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if let Some((prefix, _)) = arg.split_once('=')
            && allowed_value_flags.contains(&prefix)
        {
            i += 1;
            continue;
        }
        if allowed_value_flags.contains(&arg) {
            if i + 1 >= args.len() {
                return Err(format!("选项 {} 缺少参数值", arg));
            }
            i += 2;
            continue;
        }
        if allowed_bool_flags.contains(&arg) {
            i += 1;
            continue;
        }
        if arg.starts_with('-') {
            return Err(format!(
                "未知选项：{}（使用 appcycle --help 查看支持的参数）",
                arg
            ));
        }
        i += 1;
    }
    Ok(())
}

/// 解析非负整数选项：未提供时返回默认值；显式传入但缺值、非法或重复指定均报错退出，绝不静默回退。
fn parse_u32_flag(args: &[String], flag: &str, default_val: u32) -> Result<u32, String> {
    let eq_prefix = format!("{}=", flag);
    let mut parsed: Option<u32> = None;
    let mut i = 0;
    while i < args.len() {
        let cur = args[i].as_str();
        if cur == flag {
            let val = args
                .get(i + 1)
                .ok_or_else(|| format!("选项 {} 缺少非负整数参数值", flag))?;
            let n = val
                .parse::<u32>()
                .map_err(|_| format!("选项 {} 的值 \"{}\" 不是有效的非负整数", flag, val))?;
            if parsed.is_some() {
                return Err(format!("选项 {} 重复指定，请仅传入一次", flag));
            }
            parsed = Some(n);
            i += 2;
            continue;
        }
        if let Some(raw) = cur.strip_prefix(&eq_prefix) {
            let n = raw
                .parse::<u32>()
                .map_err(|_| format!("选项 {} 的值 \"{}\" 不是有效的非负整数", flag, raw))?;
            if parsed.is_some() {
                return Err(format!("选项 {} 重复指定，请仅传入一次", flag));
            }
            parsed = Some(n);
        }
        i += 1;
    }
    Ok(parsed.unwrap_or(default_val))
}

fn print_json(res: Result<String, String>) -> ExitCode {
    match res {
        Ok(s) => {
            println!("{}", s);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{}", e);
            ExitCode::FAILURE
        }
    }
}

/// 若命令行传入了无头 CLI 子命令，则直接执行并返回退出码；否则返回 `None` 启动 GUI。
pub fn try_run_cli() -> Option<ExitCode> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let first = args.first()?.as_str();
    // macOS Finder 双击启动 .app 时会传入 -psn_0_...，必须放行给 GUI
    if is_macos_psn_arg(first) {
        return None;
    }

    let rest = &args[1..];
    let as_json = has_flag(rest, "--json");

    match first {
        "-h" | "--help" | "help" => {
            print_help();
            Some(ExitCode::SUCCESS)
        }
        "-V" | "--version" | "version" => {
            println!("AppCycle {}", env!("CARGO_PKG_VERSION"));
            Some(ExitCode::SUCCESS)
        }
        "scan" => {
            if let Err(e) = validate_flags(rest, &["--json"], &[]) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            let settings = AppSettings::load();
            let snap = scan_local_full(&settings);
            if as_json {
                return Some(print_json(serialize_pretty_json(&snap)));
            }
            let refs: Vec<_> = snap.apps.iter().collect();
            let total_app_bytes = deduped_total_bytes(&refs);
            let clean_bytes: u64 = snap.cleanup_items.iter().map(|i| i.size_bytes).sum();
            println!(
                "已扫描 {} 款应用（去重占用 {}）· {} 项可清理（{}）· {} 项自启动配置",
                snap.apps.len(),
                format_size(total_app_bytes),
                snap.cleanup_items.len(),
                format_size(clean_bytes),
                snap.startup_items.len()
            );
            Some(ExitCode::SUCCESS)
        }
        "updates" => {
            if let Err(e) = validate_flags(rest, &["--json", "--toolchain"], &[]) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            let settings = AppSettings::load();
            if settings.offline_mode {
                eprintln!("离线模式已开启，未检测更新");
                return Some(ExitCode::FAILURE);
            }
            let snap = scan_local_full(&settings);
            let check_tc = has_flag(rest, "--toolchain") || settings.check_toolchain_updates;
            let (updates, _) = scan_updates_for_apps_full_with_progress(
                snap.apps,
                settings.check_homebrew_updates,
                check_tc,
                |_, _| {},
            );
            if as_json {
                return Some(print_json(serialize_pretty_json(&updates)));
            }
            if updates.is_empty() {
                println!("所有已检测软件均为最新版本。");
            } else {
                println!("发现 {} 项可用更新：", updates.len());
                for u in updates {
                    println!(
                        "  - [{}] {} : {} -> {}",
                        u.source.label(),
                        u.name,
                        u.from_version,
                        u.to_version
                    );
                }
            }
            Some(ExitCode::SUCCESS)
        }
        "adopt" => {
            if let Err(e) = validate_flags(rest, &["--json"], &[]) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            let settings = AppSettings::load();
            let snap = scan_local_full(&settings);
            let candidates = find_adoptable_casks(&snap.apps);
            if as_json {
                return Some(print_json(serialize_pretty_json(&candidates)));
            }
            println!("发现 {} 款可安全接管到 Homebrew 的应用：", candidates.len());
            for (aid, c) in candidates {
                let (name, ver) = snap
                    .apps
                    .iter()
                    .find(|a| a.id == aid)
                    .map(|a| (a.name.as_str(), a.version.as_str()))
                    .unwrap_or((c.cask_name.as_str(), "?"));
                println!(
                    "  - {} -> brew cask {} ({} -> {})",
                    name, c.token, ver, c.cask_version
                );
            }
            Some(ExitCode::SUCCESS)
        }
        "purge" => {
            if let Err(e) = validate_flags(rest, &["--apply", "--yes", "--json"], &["--days"]) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            let days = match parse_u32_flag(rest, "--days", 14) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{}", e);
                    return Some(ExitCode::FAILURE);
                }
            };
            let settings = AppSettings::load();
            let roots = if settings.purge_roots.is_empty() {
                default_purge_roots()
            } else {
                settings.purge_roots
            };
            let items = scan_project_artifacts(&roots, days);
            if has_flag(rest, "--apply") {
                if (days == 0 || !settings.use_trash) && !has_flag(rest, "--yes") {
                    eprintln!(
                        "安全拦截：当前{}，请在核对预览清单后追加 --yes 明确确认执行。",
                        if !settings.use_trash {
                            "已关闭废纸篓保护（将永久删除）"
                        } else {
                            "指定了 --days 0（包含当天活跃项目）"
                        }
                    );
                    return Some(ExitCode::FAILURE);
                }
                let (cleaned, reclaimed, errors) =
                    clean_purge_artifacts(&items, &roots, settings.use_trash);
                if as_json {
                    let payload = PurgeApplyReport {
                        cleaned,
                        reclaimed_bytes: reclaimed,
                        errors: errors.clone(),
                    };
                    let code = print_json(serialize_pretty_json(&payload));
                    return Some(if !errors.is_empty() {
                        ExitCode::FAILURE
                    } else {
                        code
                    });
                }
                println!(
                    "已清理 {} 个项目构建目录，释放 {}（失败 {} 项）",
                    cleaned,
                    format_size(reclaimed),
                    errors.len()
                );
                for err in &errors {
                    eprintln!("  ! {}", err);
                }
                return Some(if errors.is_empty() {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                });
            }
            if as_json {
                return Some(print_json(serialize_pretty_json(&items)));
            }
            let total: u64 = items.iter().map(|i| i.size_bytes).sum();
            println!(
                "在 {:?} 扫描到 {} 处静置 ≥{} 天的构建产物（共 {}，加 --apply 执行清理）：",
                roots,
                items.len(),
                days,
                format_size(total)
            );
            for item in items.iter().take(25) {
                println!(
                    "  - {:>9}  [{}]  {}  ({})",
                    format_size(item.size_bytes),
                    item.kind.label(),
                    item.artifact_path,
                    item.age_label
                );
            }
            Some(ExitCode::SUCCESS)
        }
        "export" => {
            if let Err(e) = validate_flags(rest, &[], &[]) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            let fmt = rest.first().map(|s| s.as_str()).unwrap_or("brewfile");
            if fmt != "brewfile" && fmt != "json" {
                eprintln!("不支持的导出格式：{}（仅支持 brewfile 或 json）", fmt);
                return Some(ExitCode::FAILURE);
            }
            let settings = AppSettings::load();
            let snap = scan_local_full(&settings);
            match fmt {
                "json" => match export_apps_json(&snap.apps) {
                    Ok(j) => {
                        println!("{}", j);
                        Some(ExitCode::SUCCESS)
                    }
                    Err(e) => {
                        eprintln!("{}", e);
                        Some(ExitCode::FAILURE)
                    }
                },
                "brewfile" => {
                    let preview = build_migration_preview(&snap.apps);
                    println!("{}", preview.brewfile_text);
                    Some(ExitCode::SUCCESS)
                }
                _ => Some(ExitCode::FAILURE),
            }
        }
        "brew" => {
            if let Err(e) = validate_flags(rest, &["--json"], &[]) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            let sub = rest
                .iter()
                .find(|a| !a.starts_with('-'))
                .map(|s| s.as_str())
                .unwrap_or("inventory");
            match sub {
                "autoremove" => match run_brew_autoremove() {
                    Ok(m) => {
                        println!("{}", m);
                        Some(ExitCode::SUCCESS)
                    }
                    Err(e) => {
                        eprintln!("{}", e);
                        Some(ExitCode::FAILURE)
                    }
                },
                "cleanup" => match run_brew_cleanup() {
                    Ok(m) => {
                        println!("{}", m);
                        Some(ExitCode::SUCCESS)
                    }
                    Err(e) => {
                        eprintln!("{}", e);
                        Some(ExitCode::FAILURE)
                    }
                },
                "inventory" => {
                    let inv = inspect_brew_inventory();
                    if as_json {
                        return Some(print_json(serialize_pretty_json(&inv)));
                    }
                    println!(
                        "Homebrew ({}) · 主动包 {} · 自动依赖 {} · Cask {} · 孤儿依赖 {} · 缓存 {} · 服务 {}",
                        inv.brew_path,
                        inv.leaves.len(),
                        inv.auto_deps.len(),
                        inv.casks.len(),
                        inv.autoremove_candidates.len(),
                        format_size(inv.cache_bytes),
                        inv.services.len()
                    );
                    Some(ExitCode::SUCCESS)
                }
                _ => {
                    eprintln!(
                        "不支持的 brew 子命令：{}（仅支持 inventory / autoremove / cleanup）",
                        sub
                    );
                    Some(ExitCode::FAILURE)
                }
            }
        }
        "extensions" => {
            if let Err(e) = validate_flags(rest, &["--json"], &[]) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            let settings = AppSettings::load();
            let snap = scan_local_full(&settings);
            let exts = scan_all_extensions(&snap.apps);
            if as_json {
                return Some(print_json(serialize_pretty_json(&exts)));
            }
            println!("共检测到 {} 项第三方系统/应用/浏览器扩展：", exts.len());
            for e in exts.iter().take(40) {
                println!("  - [{}] {} ({})", e.kind.label(), e.name, e.identifier);
            }
            Some(ExitCode::SUCCESS)
        }
        "space" => {
            if let Err(e) = validate_flags(rest, &["--json"], &[]) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            let target = rest
                .iter()
                .find(|a| !a.starts_with('-'))
                .map(|s| s.as_str())
                .unwrap_or("~");
            match scan_space_directory(target) {
                Ok(snap) => {
                    if as_json {
                        return Some(print_json(serialize_pretty_json(&snap)));
                    }
                    println!(
                        "空间透视 {} · 总计 {}：",
                        snap.root_path,
                        format_size(snap.total_bytes)
                    );
                    for e in snap.entries.iter().take(20) {
                        println!(
                            "  - {:>9} ({:>4.1}%)  {}",
                            format_size(e.size_bytes),
                            e.ratio * 100.0,
                            e.name
                        );
                    }
                    Some(ExitCode::SUCCESS)
                }
                Err(e) => {
                    eprintln!("{}", e);
                    Some(ExitCode::FAILURE)
                }
            }
        }
        "rollbacks" => {
            if let Err(e) = validate_flags(rest, &["--json"], &[]) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            let snaps = list_all_rollbacks();
            if as_json {
                return Some(print_json(serialize_pretty_json(&snaps)));
            }
            if snaps.is_empty() {
                println!("当前无 APFS 更新前快照。");
            } else {
                for s in snaps {
                    println!(
                        "  - {} v{} ({}, {})",
                        s.app_name,
                        s.version,
                        s.created_label,
                        format_size(s.size_bytes)
                    );
                }
            }
            Some(ExitCode::SUCCESS)
        }
        "defaults" => {
            if let Err(e) = validate_flags(rest, &["--json"], &[]) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            let settings = AppSettings::load();
            let snap = scan_local_full(&settings);
            let slots = scan_default_app_slots(&snap.apps);
            if as_json {
                return Some(print_json(serialize_pretty_json(&slots)));
            }
            for s in slots {
                println!("  - {:<24} -> {}", s.label, s.current_app_name);
            }
            Some(ExitCode::SUCCESS)
        }
        _ => {
            eprintln!("未知子命令：{}（使用 appcycle --help 查看全部命令）", first);
            Some(ExitCode::FAILURE)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec_s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn parse_u32_flag_rejects_missing_or_invalid_values() {
        assert_eq!(parse_u32_flag(&vec_s(&[]), "--days", 14), Ok(14));
        assert_eq!(
            parse_u32_flag(&vec_s(&["--days", "30"]), "--days", 14),
            Ok(30)
        );
        assert_eq!(parse_u32_flag(&vec_s(&["--days=0"]), "--days", 14), Ok(0));
        assert!(parse_u32_flag(&vec_s(&["--days"]), "--days", 14).is_err());
        assert!(parse_u32_flag(&vec_s(&["--days", "abc"]), "--days", 14).is_err());
        assert!(parse_u32_flag(&vec_s(&["--days", "-5"]), "--days", 14).is_err());
        assert!(parse_u32_flag(&vec_s(&["--days=xyz"]), "--days", 14).is_err());
        assert!(parse_u32_flag(&vec_s(&["--days", "7", "--days", "abc"]), "--days", 14).is_err());
        assert!(parse_u32_flag(&vec_s(&["--days", "7", "--days=14"]), "--days", 14).is_err());
    }

    #[test]
    fn validate_flags_blocks_unknown_options_and_accepts_known() {
        assert!(
            validate_flags(
                &vec_s(&["--days", "7", "--apply", "--yes", "--json"]),
                &["--apply", "--yes", "--json"],
                &["--days"]
            )
            .is_ok()
        );
        assert!(
            validate_flags(
                &vec_s(&["--days=7", "--json"]),
                &["--apply", "--yes", "--json"],
                &["--days"]
            )
            .is_ok()
        );
        assert!(validate_flags(&vec_s(&["--day", "7"]), &["--json"], &["--days"]).is_err());
        assert!(validate_flags(&vec_s(&["--days"]), &["--json"], &["--days"]).is_err());
        assert!(is_macos_psn_arg("-psn_0_12345"));
        assert!(!is_macos_psn_arg("--help"));
    }
}
