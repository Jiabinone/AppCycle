use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use appcycle_core::adopt::find_adoptable_casks;
use appcycle_core::brew_manage::{inspect_brew_inventory, run_brew_autoremove, run_brew_cleanup};
use appcycle_core::default_apps::scan_default_app_slots;
use appcycle_core::extensions::scan_all_extensions;
use appcycle_core::homebrew::export_apps_json;
use appcycle_core::icon::run_isolated_icon_extract_worker;
use appcycle_core::migration::build_migration_preview;
use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::project_purge::{
    PurgeApplyReport, clean_purge_artifacts, default_purge_roots, scan_project_artifacts,
};
use appcycle_core::rollback::list_all_rollbacks;
use appcycle_core::space_lens::scan_space_directory;
use appcycle_core::{
    AppSettings, deduped_total_bytes, format_size, scan_local_full,
    scan_updates_for_apps_full_with_progress, serialize_pretty_json,
};

/// 向标准输出安全写入一行：当下游管道提前关闭（`BrokenPipe` / `EPIPE`，例如 `| head -n 5`）时，
/// 干净返回 `Err(ExitCode::SUCCESS)` 终止输出，绝不触发 `println!` 的主线程 Panic。
pub(crate) fn write_stdout_line(args: std::fmt::Arguments<'_>) -> Result<(), ExitCode> {
    let mut out = io::stdout().lock();
    match out.write_fmt(args).and_then(|_| out.write_all(b"\n")) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Err(ExitCode::SUCCESS),
        Err(e) => {
            let _ = writeln!(io::stderr(), "写入标准输出失败: {}", e);
            Err(ExitCode::FAILURE)
        }
    }
}

macro_rules! cli_println {
    ($($arg:tt)*) => {
        if let Err(code) = $crate::cli::write_stdout_line(format_args!($($arg)*)) {
            return code;
        }
    };
}
pub(crate) use cli_println;

macro_rules! cli_some_println {
    ($($arg:tt)*) => {
        if let Err(code) = $crate::cli::write_stdout_line(format_args!($($arg)*)) {
            return Some(code);
        }
    };
}

fn print_help() -> ExitCode {
    cli_println!(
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
  appcycle export [brewfile|json]    导出换机 Brewfile 或完整应用清单 JSON
  appcycle brew [inventory|autoremove|cleanup] [--json]
                                     查看 Homebrew 全景或执行孤儿依赖/缓存清理
  appcycle extensions [--json]       列出系统扩展、App 插件与浏览器扩展
  appcycle space [PATH] [--json]     分析指定目录真实物理空间占比（默认 ~）
  appcycle rollbacks [--json]        列出所有 APFS 更新前快照
  appcycle defaults [--json]         查看常用文件类型与协议默认打开方式
  appcycle ps [--orphans] [--cpu] [--limit N] [--json]
                                     查看统一内存压力、应用家族真实内存排行或孤儿后台进程
  appcycle ports [PORT] [--kill] [--force] [--json]
                                     零 lsof 查看本机监听端口或指定端口一键释放
  appcycle --version                 输出版本号",
        env!("CARGO_PKG_VERSION")
    );
    ExitCode::SUCCESS
}

pub(crate) fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn is_macos_psn_arg(arg: &str) -> bool {
    arg.starts_with("-psn_")
}

/// 严格校验子命令选项：显式拦截未知 `-*` 选项，防止拼写错误静默退回默认值。
pub(crate) fn validate_flags(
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
                sanitize_terminal_text(arg)
            ));
        }
        i += 1;
    }
    Ok(())
}

/// 解析非负整数选项：未提供时返回默认值；显式传入但缺值、非法或重复指定均报错退出，绝不静默回退。
pub(crate) fn parse_u32_flag(args: &[String], flag: &str, default_val: u32) -> Result<u32, String> {
    let eq_prefix = format!("{}=", flag);
    let mut parsed: Option<u32> = None;
    let mut i = 0;
    while i < args.len() {
        let cur = args[i].as_str();
        if cur == flag {
            let val = args
                .get(i + 1)
                .ok_or_else(|| format!("选项 {} 缺少非负整数参数值", flag))?;
            let n = val.parse::<u32>().map_err(|_| {
                format!(
                    "选项 {} 的值 \"{}\" 不是有效的非负整数",
                    flag,
                    sanitize_terminal_text(val)
                )
            })?;
            if parsed.is_some() {
                return Err(format!("选项 {} 重复指定，请仅传入一次", flag));
            }
            parsed = Some(n);
            i += 2;
            continue;
        }
        if let Some(raw) = cur.strip_prefix(&eq_prefix) {
            let n = raw.parse::<u32>().map_err(|_| {
                format!(
                    "选项 {} 的值 \"{}\" 不是有效的非负整数",
                    flag,
                    sanitize_terminal_text(raw)
                )
            })?;
            if parsed.is_some() {
                return Err(format!("选项 {} 重复指定，请仅传入一次", flag));
            }
            parsed = Some(n);
        }
        i += 1;
    }
    Ok(parsed.unwrap_or(default_val))
}

pub(crate) fn print_json(res: Result<String, String>) -> ExitCode {
    match res {
        Ok(s) => {
            cli_println!("{}", s);
            ExitCode::SUCCESS
        }
        Err(e) => {
            let _ = writeln!(io::stderr(), "{}", sanitize_terminal_text(&e));
            ExitCode::FAILURE
        }
    }
}

/// 若命令行传入了无头 CLI 子命令，则直接执行并返回退出码；否则返回 `None` 启动 GUI。
pub fn try_run_cli() -> Option<ExitCode> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let first = args.first()?.as_str();
    if is_macos_psn_arg(first) {
        return None;
    }

    let rest = &args[1..];
    // 内部主线程 AppKit 图标提取短命隔离子进程入口
    if first == "__extract-icon" {
        if rest.len() == 2
            && run_isolated_icon_extract_worker(Path::new(&rest[0]), Path::new(&rest[1]))
        {
            return Some(ExitCode::SUCCESS);
        }
        return Some(ExitCode::FAILURE);
    }

    let as_json = has_flag(rest, "--json");

    match first {
        "-h" | "--help" | "help" => Some(print_help()),
        "-V" | "--version" | "version" => {
            cli_some_println!("AppCycle {}", env!("CARGO_PKG_VERSION"));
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
            cli_some_println!(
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
                cli_some_println!("所有已检测软件均为最新版本。");
            } else {
                cli_some_println!("发现 {} 项可用更新：", updates.len());
                for u in updates {
                    cli_some_println!(
                        "  - [{}] {} : {} -> {}",
                        u.source.label(),
                        sanitize_terminal_text(&u.name),
                        sanitize_terminal_text(&u.from_version),
                        sanitize_terminal_text(&u.to_version)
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
            cli_some_println!("发现 {} 款可安全接管到 Homebrew 的应用：", candidates.len());
            for (aid, c) in candidates {
                let (name, ver) = snap
                    .apps
                    .iter()
                    .find(|a| a.id == aid)
                    .map(|a| (a.name.as_str(), a.version.as_str()))
                    .unwrap_or((c.cask_name.as_str(), "?"));
                cli_some_println!(
                    "  - {} -> brew cask {} ({} -> {})",
                    sanitize_terminal_text(name),
                    sanitize_terminal_text(&c.token),
                    sanitize_terminal_text(ver),
                    sanitize_terminal_text(&c.cask_version)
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
                cli_some_println!(
                    "已清理 {} 个项目构建目录，释放 {}（失败 {} 项）",
                    cleaned,
                    format_size(reclaimed),
                    errors.len()
                );
                for err in &errors {
                    eprintln!("  ! {}", sanitize_terminal_text(err));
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
            cli_some_println!(
                "在 {:?} 扫描到 {} 处静置 ≥{} 天的构建产物（共 {}，加 --apply 执行清理）：",
                roots,
                items.len(),
                days,
                format_size(total)
            );
            for item in items.iter().take(25) {
                cli_some_println!(
                    "  - {:>9}  [{}]  {}  ({})",
                    format_size(item.size_bytes),
                    item.kind.label(),
                    sanitize_terminal_text(&item.artifact_path),
                    sanitize_terminal_text(&item.age_label)
                );
            }
            Some(ExitCode::SUCCESS)
        }
        "export" => {
            if let Err(e) = validate_flags(rest, &[], &[]) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            if rest.len() > 1 {
                eprintln!("export 子命令最多接受一个格式参数（brewfile 或 json）");
                return Some(ExitCode::FAILURE);
            }
            let fmt = rest.first().map(|s| s.as_str()).unwrap_or("brewfile");
            if fmt != "brewfile" && fmt != "json" {
                eprintln!(
                    "不支持的导出格式：{}（仅支持 brewfile 或 json）",
                    sanitize_terminal_text(fmt)
                );
                return Some(ExitCode::FAILURE);
            }
            let settings = AppSettings::load();
            let snap = scan_local_full(&settings);
            match fmt {
                "json" => Some(print_json(export_apps_json(&snap.apps))),
                "brewfile" => {
                    let preview = build_migration_preview(&snap.apps);
                    cli_some_println!("{}", preview.brewfile_text);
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
            let pos: Vec<&str> = rest
                .iter()
                .filter(|a| !a.starts_with('-'))
                .map(String::as_str)
                .collect();
            if pos.len() > 1 {
                eprintln!("brew 子命令最多接受一个动作参数（inventory / autoremove / cleanup）");
                return Some(ExitCode::FAILURE);
            }
            let sub = pos.first().copied().unwrap_or("inventory");
            match sub {
                "autoremove" => match run_brew_autoremove() {
                    Ok(m) => {
                        if as_json {
                            return Some(print_json(serialize_pretty_json(&m)));
                        }
                        cli_some_println!("{}", sanitize_terminal_text(&m));
                        Some(ExitCode::SUCCESS)
                    }
                    Err(e) => {
                        eprintln!("{}", sanitize_terminal_text(&e));
                        Some(ExitCode::FAILURE)
                    }
                },
                "cleanup" => match run_brew_cleanup() {
                    Ok(m) => {
                        if as_json {
                            return Some(print_json(serialize_pretty_json(&m)));
                        }
                        cli_some_println!("{}", sanitize_terminal_text(&m));
                        Some(ExitCode::SUCCESS)
                    }
                    Err(e) => {
                        eprintln!("{}", sanitize_terminal_text(&e));
                        Some(ExitCode::FAILURE)
                    }
                },
                "inventory" => {
                    let inv = inspect_brew_inventory();
                    if as_json {
                        return Some(print_json(serialize_pretty_json(&inv)));
                    }
                    cli_some_println!(
                        "Homebrew ({}) · 主动包 {} · 自动依赖 {} · Cask {} · 孤儿依赖 {} · 缓存 {} · 服务 {}",
                        sanitize_terminal_text(&inv.brew_path),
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
                        sanitize_terminal_text(sub)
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
            cli_some_println!("共检测到 {} 项第三方系统/应用/浏览器扩展：", exts.len());
            for e in exts.iter().take(40) {
                cli_some_println!(
                    "  - [{}] {} ({})",
                    e.kind.label(),
                    sanitize_terminal_text(&e.name),
                    sanitize_terminal_text(&e.identifier)
                );
            }
            Some(ExitCode::SUCCESS)
        }
        "space" => {
            if let Err(e) = validate_flags(rest, &["--json"], &[]) {
                eprintln!("{}", e);
                return Some(ExitCode::FAILURE);
            }
            let pos: Vec<&str> = rest
                .iter()
                .filter(|a| !a.starts_with('-'))
                .map(String::as_str)
                .collect();
            if pos.len() > 1 {
                eprintln!("space 子命令最多接受一个目录路径参数");
                return Some(ExitCode::FAILURE);
            }
            let target = pos.first().copied().unwrap_or("~");
            match scan_space_directory(target) {
                Ok(snap) => {
                    if as_json {
                        return Some(print_json(serialize_pretty_json(&snap)));
                    }
                    cli_some_println!(
                        "空间透视 {} · 总计 {}：",
                        sanitize_terminal_text(&snap.root_path),
                        format_size(snap.total_bytes)
                    );
                    for e in snap.entries.iter().take(20) {
                        cli_some_println!(
                            "  - {:>9} ({:>4.1}%)  {}",
                            format_size(e.size_bytes),
                            e.ratio * 100.0,
                            sanitize_terminal_text(&e.name)
                        );
                    }
                    Some(ExitCode::SUCCESS)
                }
                Err(e) => {
                    eprintln!("{}", sanitize_terminal_text(&e));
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
                cli_some_println!("当前无 APFS 更新前快照。");
            } else {
                for s in snaps {
                    cli_some_println!(
                        "  - {} v{} ({}, {})",
                        sanitize_terminal_text(&s.app_name),
                        sanitize_terminal_text(&s.version),
                        sanitize_terminal_text(&s.created_label),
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
                cli_some_println!(
                    "  - {:<24} -> {}",
                    s.label,
                    sanitize_terminal_text(&s.current_app_name)
                );
            }
            Some(ExitCode::SUCCESS)
        }
        "ps" => Some(crate::cli_runtime::run_cli_ps(rest, as_json)),
        "ports" => Some(crate::cli_runtime::run_cli_ports(rest, as_json)),
        _ => {
            eprintln!(
                "未知子命令：{}（使用 appcycle --help 查看全部命令）",
                sanitize_terminal_text(first)
            );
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
