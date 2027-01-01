//! 无头 CLI Homebrew 深度运维与健康诊断子命令：`appcycle brew ...`。

use std::process::ExitCode;

use appcycle_core::brew_manage::doctor::{
    BrewDoctorReport, format_brew_doctor_markdown, run_brew_doctor,
};
use appcycle_core::brew_manage::{
    BrewPackageInfo, BrewServiceEntry, format_brew_cleanup_preview_markdown,
    format_brew_inventory_markdown, format_brew_package_info_markdown,
    format_brew_services_markdown, format_brewfile_from_inventory, inspect_brew_inventory,
    inspect_brew_package_info, preview_brew_cleanup, run_brew_autoremove, run_brew_cleanup,
};
use appcycle_core::homebrew::is_valid_brew_package_name;
use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::{format_size, serialize_pretty_json};

use crate::cli::{cli_println, has_flag, print_json, validate_flags};
use crate::i18n::{Locale, cli as i18n_cli, current_locale, pick_for};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BrewOutputFormat {
    Text,
    Json,
    Markdown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BrewServicesFilter {
    All,
    Running,
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum BrewCliCommand {
    Inventory(BrewOutputFormat),
    Doctor {
        strict: bool,
        fmt: BrewOutputFormat,
    },
    Services {
        filter: BrewServicesFilter,
        fmt: BrewOutputFormat,
    },
    Info {
        package: String,
        fmt: BrewOutputFormat,
    },
    Cleanup {
        dry_run: bool,
        fmt: BrewOutputFormat,
    },
    Autoremove {
        as_json: bool,
    },
    Brewfile,
}

fn parse_output_format(rest: &[String], loc: Locale) -> Result<BrewOutputFormat, String> {
    let as_json = has_flag(rest, "--json");
    let as_markdown = has_flag(rest, "--markdown");
    if as_json && as_markdown {
        return Err(i18n_cli::err_doctor_conflicting_formats(loc).to_string());
    }
    if as_json {
        Ok(BrewOutputFormat::Json)
    } else if as_markdown {
        Ok(BrewOutputFormat::Markdown)
    } else {
        Ok(BrewOutputFormat::Text)
    }
}

fn ensure_max_positionals(pos: &[&str], max_len: usize, loc: Locale) -> Result<(), String> {
    if pos.len() > max_len {
        return Err(i18n_cli::err_brew_too_many_args(loc).to_string());
    }
    Ok(())
}

pub(crate) fn parse_brew_cli_args(rest: &[String], loc: Locale) -> Result<BrewCliCommand, String> {
    let pos: Vec<&str> = rest
        .iter()
        .filter(|a| !a.starts_with('-'))
        .map(String::as_str)
        .collect();
    let sub = pos.first().copied().unwrap_or("inventory");

    match sub {
        "inventory" => {
            validate_flags(rest, &["--json", "--markdown"], &[])?;
            ensure_max_positionals(&pos, 1, loc)?;
            Ok(BrewCliCommand::Inventory(parse_output_format(rest, loc)?))
        }
        "doctor" => {
            validate_flags(rest, &["--strict", "--json", "--markdown"], &[])?;
            ensure_max_positionals(&pos, 1, loc)?;
            Ok(BrewCliCommand::Doctor {
                strict: has_flag(rest, "--strict"),
                fmt: parse_output_format(rest, loc)?,
            })
        }
        "services" => {
            validate_flags(
                rest,
                &["--running", "--stopped", "--json", "--markdown"],
                &[],
            )?;
            ensure_max_positionals(&pos, 1, loc)?;
            let running = has_flag(rest, "--running");
            let stopped = has_flag(rest, "--stopped");
            if running && stopped {
                return Err(pick_for(
                    loc,
                    "选项 --running 与 --stopped 不能同时使用，请择一指定",
                    "Options --running and --stopped cannot be used together",
                )
                .to_string());
            }
            let filter = if running {
                BrewServicesFilter::Running
            } else if stopped {
                BrewServicesFilter::Stopped
            } else {
                BrewServicesFilter::All
            };
            Ok(BrewCliCommand::Services {
                filter,
                fmt: parse_output_format(rest, loc)?,
            })
        }
        "info" => {
            validate_flags(rest, &["--json", "--markdown"], &[])?;
            let Some(&pkg) = pos.get(1) else {
                return Err(pick_for(
                    loc,
                    "info 子命令需要指定软件包名称，例如：appcycle brew info ripgrep",
                    "The `info` subcommand requires a package name, e.g., `appcycle brew info ripgrep`",
                )
                .to_string());
            };
            ensure_max_positionals(&pos, 2, loc)?;
            if !is_valid_brew_package_name(pkg) {
                let safe = sanitize_terminal_text(pkg);
                return Err(match loc {
                    Locale::ZhHans => format!("非法的 Homebrew 包名：{}", safe),
                    Locale::En => format!("Invalid Homebrew package name: {}", safe),
                });
            }
            Ok(BrewCliCommand::Info {
                package: pkg.to_string(),
                fmt: parse_output_format(rest, loc)?,
            })
        }
        "cleanup" => {
            validate_flags(rest, &["--dry-run", "--json", "--markdown"], &[])?;
            ensure_max_positionals(&pos, 1, loc)?;
            let dry_run = has_flag(rest, "--dry-run");
            let fmt = parse_output_format(rest, loc)?;
            if !dry_run && fmt == BrewOutputFormat::Markdown {
                return Err(pick_for(
                    loc,
                    "cleanup 子命令仅在启用 --dry-run 预演时支持 --markdown 输出",
                    "`brew cleanup --markdown` is only supported together with `--dry-run`",
                )
                .to_string());
            }
            Ok(BrewCliCommand::Cleanup { dry_run, fmt })
        }
        "autoremove" => {
            validate_flags(rest, &["--json"], &[])?;
            ensure_max_positionals(&pos, 1, loc)?;
            Ok(BrewCliCommand::Autoremove {
                as_json: has_flag(rest, "--json"),
            })
        }
        "brewfile" => {
            validate_flags(rest, &[], &[])?;
            ensure_max_positionals(&pos, 1, loc)?;
            Ok(BrewCliCommand::Brewfile)
        }
        other => Err(i18n_cli::err_brew_unsupported_sub(
            &sanitize_terminal_text(other),
            loc,
        )),
    }
}

pub(crate) fn filter_brew_services(
    services: &[BrewServiceEntry],
    filter: BrewServicesFilter,
) -> Vec<BrewServiceEntry> {
    services
        .iter()
        .filter(|svc| match filter {
            BrewServicesFilter::All => true,
            BrewServicesFilter::Running => svc.is_running(),
            BrewServicesFilter::Stopped => !svc.is_running(),
        })
        .cloned()
        .collect()
}

pub(crate) fn brew_doctor_exit_code(report: &BrewDoctorReport, strict: bool) -> ExitCode {
    if strict && !report.healthy {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn format_opt_line(label: &str, val: Option<&str>) -> Option<String> {
    val.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("  {}: {}", label, sanitize_terminal_text(s)))
}

fn print_doctor_text(report: &BrewDoctorReport, loc: Locale) -> ExitCode {
    if report.healthy {
        cli_println!(
            "{}",
            pick_for(
                loc,
                "Homebrew 环境健康（Ready to brew，0 项告警）。",
                "Homebrew environment is healthy (Ready to brew, 0 warnings).",
            )
        );
        return ExitCode::SUCCESS;
    }
    if !report.warnings.is_empty() {
        cli_println!(
            "{}",
            match loc {
                Locale::ZhHans => format!("发现 {} 项 Homebrew 环境告警：", report.warnings.len()),
                Locale::En => format!(
                    "Found {} Homebrew doctor warning(s):",
                    report.warnings.len()
                ),
            }
        );
        for (idx, warn) in report.warnings.iter().enumerate() {
            cli_println!(
                "  {}. [{}] {}",
                idx + 1,
                warn.category.label(loc),
                sanitize_terminal_text(&warn.title)
            );
            if let Some(cmd) = &warn.suggested_cmd {
                cli_println!(
                    "{}",
                    i18n_cli::doctor_suggested_cmd(&sanitize_terminal_text(cmd), loc)
                );
            }
        }
        return ExitCode::SUCCESS;
    }
    cli_println!(
        "{}",
        pick_for(
            loc,
            "brew doctor 检测到异常输出：",
            "brew doctor exited with non-zero status:"
        )
    );
    if !report.raw_output.trim().is_empty() {
        cli_println!("{}", sanitize_terminal_text(&report.raw_output));
    }
    ExitCode::SUCCESS
}

fn print_services_text(services: &[BrewServiceEntry], loc: Locale) -> ExitCode {
    if services.is_empty() {
        cli_println!(
            "{}",
            pick_for(
                loc,
                "当前筛选条件下无匹配的 Homebrew 后台服务。",
                "No matching Homebrew services found.",
            )
        );
        return ExitCode::SUCCESS;
    }
    let running = services.iter().filter(|s| s.is_running()).count();
    cli_println!(
        "{}",
        match loc {
            Locale::ZhHans => format!(
                "Homebrew 后台服务（共 {} 项，运行中 {} 项）：",
                services.len(),
                running
            ),
            Locale::En => format!(
                "Homebrew Services ({} total, {} running):",
                services.len(),
                running
            ),
        }
    );
    for svc in services {
        let user = if svc.user.trim().is_empty() {
            "-"
        } else {
            &svc.user
        };
        let plist = if svc.plist_path.trim().is_empty() {
            "-"
        } else {
            &svc.plist_path
        };
        cli_println!(
            "  - {:<24} {:<10} user={}  {}",
            sanitize_terminal_text(&svc.name),
            sanitize_terminal_text(&svc.status),
            sanitize_terminal_text(user),
            sanitize_terminal_text(plist),
        );
    }
    ExitCode::SUCCESS
}

fn print_package_info_text(info: &BrewPackageInfo, loc: Locale) -> ExitCode {
    let kind = if info.is_cask { "Cask" } else { "Formula" };
    let ver = if info.version.trim().is_empty() {
        "-"
    } else {
        &info.version
    };
    cli_println!(
        "{} ({}) · v{}",
        sanitize_terminal_text(&info.name),
        kind,
        sanitize_terminal_text(ver)
    );
    if !info.installed_versions.is_empty() {
        let installed: Vec<String> = info
            .installed_versions
            .iter()
            .map(|v| sanitize_terminal_text(v))
            .collect();
        cli_println!(
            "  {}: {}",
            pick_for(loc, "已装版本", "Installed"),
            installed.join(", ")
        );
    }
    if !info.is_cask || info.pinned {
        let pin_str = if info.pinned {
            pick_for(loc, "已锁定 (Pinned)", "Pinned")
        } else {
            pick_for(loc, "未锁定", "Not pinned")
        };
        cli_println!("  {}: {}", pick_for(loc, "锁定状态", "Pin"), pin_str);
    }
    for line in [
        format_opt_line(pick_for(loc, "简介", "Description"), info.desc.as_deref()),
        format_opt_line("Tap", info.tap.as_deref()),
        format_opt_line(pick_for(loc, "主页", "Homepage"), info.homepage.as_deref()),
    ]
    .into_iter()
    .flatten()
    {
        cli_println!("{}", line);
    }
    if !info.dependencies.is_empty() {
        let deps: Vec<String> = info
            .dependencies
            .iter()
            .map(|d| sanitize_terminal_text(d))
            .collect();
        cli_println!(
            "  {} ({}): {}",
            pick_for(loc, "直接依赖", "Dependencies"),
            deps.len(),
            deps.join(", ")
        );
    }
    if let Some(caveats) = info
        .caveats
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        cli_println!("  Caveats:");
        for line in caveats.lines() {
            cli_println!("    {}", sanitize_terminal_text(line));
        }
    }
    ExitCode::SUCCESS
}

fn run_brew_mutation_output(res: Result<String, String>, as_json: bool) -> ExitCode {
    match res {
        Ok(msg) if as_json => print_json(serialize_pretty_json(&msg)),
        Ok(msg) => {
            cli_println!("{}", sanitize_terminal_text(&msg));
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{}", sanitize_terminal_text(&err));
            ExitCode::FAILURE
        }
    }
}

/// `appcycle brew [inventory | doctor | services | info | cleanup | autoremove | brewfile]`
pub(crate) fn run_cli_brew(rest: &[String], _as_json: bool) -> ExitCode {
    let loc = current_locale();
    let cmd = match parse_brew_cli_args(rest, loc) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", e);
            return ExitCode::FAILURE;
        }
    };

    match cmd {
        BrewCliCommand::Inventory(fmt) => {
            let inv = inspect_brew_inventory();
            match fmt {
                BrewOutputFormat::Json => print_json(serialize_pretty_json(&inv)),
                BrewOutputFormat::Markdown => {
                    cli_println!("{}", format_brew_inventory_markdown(&inv, loc));
                    ExitCode::SUCCESS
                }
                BrewOutputFormat::Text => {
                    cli_println!(
                        "{}",
                        i18n_cli::brew_inventory_summary(
                            &sanitize_terminal_text(&inv.brew_path),
                            inv.leaves.len(),
                            inv.auto_deps.len(),
                            inv.casks.len(),
                            inv.autoremove_candidates.len(),
                            &format_size(inv.cache_bytes),
                            inv.services.len(),
                            loc
                        )
                    );
                    ExitCode::SUCCESS
                }
            }
        }
        BrewCliCommand::Doctor { strict, fmt } => {
            let report = match run_brew_doctor() {
                Ok(r) => r,
                Err(e) => {
                    eprintln!("{}", sanitize_terminal_text(&e));
                    return ExitCode::FAILURE;
                }
            };
            let exit_code = brew_doctor_exit_code(&report, strict);
            let out_code = match fmt {
                BrewOutputFormat::Json => print_json(serialize_pretty_json(&report)),
                BrewOutputFormat::Markdown => {
                    cli_println!(
                        failed = exit_code != ExitCode::SUCCESS,
                        "{}",
                        format_brew_doctor_markdown(&report, loc)
                    );
                    ExitCode::SUCCESS
                }
                BrewOutputFormat::Text => print_doctor_text(&report, loc),
            };
            if out_code != ExitCode::SUCCESS {
                out_code
            } else {
                exit_code
            }
        }
        BrewCliCommand::Services { filter, fmt } => {
            let inv = inspect_brew_inventory();
            if !inv.available {
                eprintln!(
                    "{}",
                    pick_for(loc, "未检测到 Homebrew", "Homebrew not detected")
                );
                return ExitCode::FAILURE;
            }
            let filtered = filter_brew_services(&inv.services, filter);
            let filter_label = match filter {
                BrewServicesFilter::All => None,
                BrewServicesFilter::Running => Some(pick_for(
                    loc,
                    "仅运行中 (--running)",
                    "Running only (--running)",
                )),
                BrewServicesFilter::Stopped => Some(pick_for(
                    loc,
                    "仅已停止 (--stopped)",
                    "Stopped only (--stopped)",
                )),
            };
            match fmt {
                BrewOutputFormat::Json => print_json(serialize_pretty_json(&filtered)),
                BrewOutputFormat::Markdown => {
                    cli_println!(
                        "{}",
                        format_brew_services_markdown(&filtered, filter_label, loc)
                    );
                    ExitCode::SUCCESS
                }
                BrewOutputFormat::Text => print_services_text(&filtered, loc),
            }
        }
        BrewCliCommand::Info { package, fmt } => {
            let info = match inspect_brew_package_info(&package, false) {
                Ok(i) => i,
                Err(err_formula) => match inspect_brew_package_info(&package, true) {
                    Ok(i) => i,
                    Err(_) => {
                        eprintln!("{}", sanitize_terminal_text(&err_formula));
                        return ExitCode::FAILURE;
                    }
                },
            };
            match fmt {
                BrewOutputFormat::Json => print_json(serialize_pretty_json(&info)),
                BrewOutputFormat::Markdown => {
                    cli_println!("{}", format_brew_package_info_markdown(&info, loc));
                    ExitCode::SUCCESS
                }
                BrewOutputFormat::Text => print_package_info_text(&info, loc),
            }
        }
        BrewCliCommand::Cleanup { dry_run, fmt } => {
            if !dry_run {
                return run_brew_mutation_output(run_brew_cleanup(), fmt == BrewOutputFormat::Json);
            }
            let preview = match preview_brew_cleanup() {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("{}", sanitize_terminal_text(&e));
                    return ExitCode::FAILURE;
                }
            };
            match fmt {
                BrewOutputFormat::Json => print_json(serialize_pretty_json(&preview)),
                BrewOutputFormat::Markdown => {
                    cli_println!("{}", format_brew_cleanup_preview_markdown(&preview, loc));
                    ExitCode::SUCCESS
                }
                BrewOutputFormat::Text => {
                    cli_println!(
                        "{}",
                        match loc {
                            Locale::ZhHans => format!(
                                "Homebrew 清理预演 (Dry-Run)：共 {} 项待清理",
                                preview.total_count
                            ),
                            Locale::En => format!(
                                "Homebrew cleanup dry-run: {} removable item(s)",
                                preview.total_count
                            ),
                        }
                    );
                    if let Some(hint) = preview
                        .summary_hint
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        cli_println!("  {}", sanitize_terminal_text(hint));
                    }
                    for entry in &preview.entries {
                        cli_println!("  - {}", sanitize_terminal_text(entry));
                    }
                    ExitCode::SUCCESS
                }
            }
        }
        BrewCliCommand::Autoremove { as_json } => {
            run_brew_mutation_output(run_brew_autoremove(), as_json)
        }
        BrewCliCommand::Brewfile => {
            let inv = inspect_brew_inventory();
            if !inv.available {
                eprintln!(
                    "{}",
                    pick_for(loc, "未检测到 Homebrew", "Homebrew not detected")
                );
                return ExitCode::FAILURE;
            }
            cli_println!(
                "{}",
                format_brewfile_from_inventory(&inv).trim_end_matches('\n')
            );
            ExitCode::SUCCESS
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::brew_manage::doctor::{BrewDoctorCategory, BrewDoctorWarning};

    fn vec_s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    fn svc(name: &str, status: &str) -> BrewServiceEntry {
        BrewServiceEntry {
            name: name.to_string(),
            status: status.to_string(),
            user: String::new(),
            plist_path: String::new(),
        }
    }

    #[test]
    fn parse_brew_cli_args_supports_all_subcommands_and_defaults_to_inventory() {
        use BrewCliCommand as Cmd;
        use BrewOutputFormat as Fmt;
        use BrewServicesFilter as Flt;

        let cases: &[(&[&str], Locale, Cmd)] = &[
            (&[], Locale::En, Cmd::Inventory(Fmt::Text)),
            (
                &["inventory", "--markdown"],
                Locale::ZhHans,
                Cmd::Inventory(Fmt::Markdown),
            ),
            (&["--json"], Locale::En, Cmd::Inventory(Fmt::Json)),
            (
                &["doctor", "--strict", "--json"],
                Locale::En,
                Cmd::Doctor {
                    strict: true,
                    fmt: Fmt::Json,
                },
            ),
            (
                &["services", "--running", "--markdown"],
                Locale::En,
                Cmd::Services {
                    filter: Flt::Running,
                    fmt: Fmt::Markdown,
                },
            ),
            (
                &["services", "--stopped"],
                Locale::ZhHans,
                Cmd::Services {
                    filter: Flt::Stopped,
                    fmt: Fmt::Text,
                },
            ),
            (
                &["info", "postgresql@16", "--markdown"],
                Locale::En,
                Cmd::Info {
                    package: "postgresql@16".into(),
                    fmt: Fmt::Markdown,
                },
            ),
            (
                &["cleanup", "--dry-run", "--markdown"],
                Locale::En,
                Cmd::Cleanup {
                    dry_run: true,
                    fmt: Fmt::Markdown,
                },
            ),
            (
                &["cleanup", "--json"],
                Locale::En,
                Cmd::Cleanup {
                    dry_run: false,
                    fmt: Fmt::Json,
                },
            ),
            (
                &["autoremove", "--json"],
                Locale::En,
                Cmd::Autoremove { as_json: true },
            ),
            (&["brewfile"], Locale::En, Cmd::Brewfile),
        ];
        for (args, loc, expected) in cases {
            assert_eq!(
                parse_brew_cli_args(&vec_s(args), *loc),
                Ok(expected.clone()),
                "{args:?}"
            );
        }
    }

    #[test]
    fn parse_brew_cli_args_rejects_conflicts_invalid_packages_and_extra_args() {
        for bad_args in [
            vec_s(&["--json", "--markdown"]),
            vec_s(&["doctor", "--json", "--markdown"]),
            vec_s(&["services", "--running", "--stopped"]),
            vec_s(&["services", "--json", "--markdown"]),
            vec_s(&["cleanup", "--markdown"]),
            vec_s(&["cleanup", "--dry-run", "--json", "--markdown"]),
            vec_s(&["autoremove", "--markdown"]),
            vec_s(&["autoremove", "--dry-run"]),
            vec_s(&["brewfile", "--json"]),
            vec_s(&["brewfile", "--markdown"]),
            vec_s(&["brewfile", "extra"]),
            vec_s(&["inventory", "extra"]),
            vec_s(&["doctor", "extra"]),
            vec_s(&["--strict"]),
            vec_s(&["--unknown"]),
            vec_s(&["unknown-sub"]),
            vec_s(&["info"]),
            vec_s(&["info", "--evil"]),
            vec_s(&["info", "../passwd"]),
            vec_s(&["info", "foo;rm"]),
            vec_s(&["info", "git", "ripgrep"]),
        ] {
            assert!(
                parse_brew_cli_args(&bad_args, Locale::En).is_err(),
                "en: {bad_args:?}"
            );
            assert!(
                parse_brew_cli_args(&bad_args, Locale::ZhHans).is_err(),
                "zh: {bad_args:?}"
            );
        }
    }

    #[test]
    fn filter_brew_services_filters_running_and_stopped() {
        let services = vec![
            svc("postgres", "started"),
            svc("redis", "Running"),
            svc("mysql", "stopped"),
            svc("nginx", "none"),
        ];
        assert_eq!(
            filter_brew_services(&services, BrewServicesFilter::All).len(),
            4
        );
        let running = filter_brew_services(&services, BrewServicesFilter::Running);
        assert_eq!(
            running.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            vec!["postgres", "redis"]
        );
        let stopped = filter_brew_services(&services, BrewServicesFilter::Stopped);
        assert_eq!(
            stopped.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            vec!["mysql", "nginx"]
        );
    }

    #[test]
    fn brew_doctor_exit_code_respects_strict_mode() {
        let healthy = BrewDoctorReport {
            healthy: true,
            warnings: vec![],
            raw_output: "ready".into(),
        };
        let unhealthy = BrewDoctorReport {
            healthy: false,
            warnings: vec![BrewDoctorWarning {
                category: BrewDoctorCategory::UnlinkedKeg,
                title: "Unlinked kegs".into(),
                detail: String::new(),
                suggested_cmd: None,
            }],
            raw_output: String::new(),
        };
        assert_eq!(brew_doctor_exit_code(&healthy, false), ExitCode::SUCCESS);
        assert_eq!(brew_doctor_exit_code(&healthy, true), ExitCode::SUCCESS);
        assert_eq!(brew_doctor_exit_code(&unhealthy, false), ExitCode::SUCCESS);
        assert_eq!(brew_doctor_exit_code(&unhealthy, true), ExitCode::FAILURE);
    }
}
