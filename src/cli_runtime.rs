//! 无头 CLI 运行态治理子命令：`appcycle ps`（应用家族物理内存/CPU/孤儿暗桩）与 `appcycle ports`（零 `lsof` 端口查杀）。

use std::process::ExitCode;
use std::time::Duration;

use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::proc_ffi::query_pid_live_identity;
use appcycle_core::runtime::sleep_blockers::SleepBlockerFilter;
use appcycle_core::runtime::{format_runtime_markdown, sample_runtime_once};
use appcycle_core::{AppSettings, format_size, scan_fast, serialize_pretty_json};

use crate::cli::{
    cli_println, find_single_value_flag, has_flag, parse_u32_flag, print_json,
    reject_unexpected_positionals, validate_flags,
};
use crate::i18n::{Locale, cli as i18n_cli, current_locale, pick_for};

#[path = "cli_runtime_ext.rs"]
mod cli_runtime_ext;

pub(crate) fn wait_pid_exit_briefly(pid: u32, start_tvsec: u64, max_wait: Duration) -> bool {
    let step = Duration::from_millis(50);
    let mut waited = Duration::ZERO;
    loop {
        match query_pid_live_identity(pid) {
            None => return true,
            Some((live_st, _, _)) if start_tvsec > 0 && live_st != start_tvsec => return true,
            Some(_) => {
                if waited >= max_wait {
                    return false;
                }
                std::thread::sleep(step);
                waited += step;
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PsCliOptions {
    pub only_orphans: bool,
    pub sort_cpu: bool,
    pub as_json: bool,
    pub as_markdown: bool,
    pub sleep_blockers: bool,
    pub actionable_only: bool,
    pub search: String,
    pub limit: usize,
}

impl PsCliOptions {
    fn sleep_filter(&self) -> SleepBlockerFilter {
        if self.actionable_only {
            SleepBlockerFilter::Actionable
        } else {
            SleepBlockerFilter::All
        }
    }

    fn empty_sleep_search(&self, loc: Locale) -> &'static str {
        match (loc, self.as_markdown) {
            (Locale::ZhHans, false) => "没有匹配的休眠断言",
            (Locale::En, false) => "No matching sleep assertions",
            (Locale::ZhHans, true) => "# 休眠拦截与电源断言\n\n没有匹配的休眠断言",
            (Locale::En, true) => {
                "# Sleep Blockers & Power Assertions\n\nNo matching sleep assertions"
            }
        }
    }
}

pub(crate) fn parse_ps_options(
    rest: &[String],
    as_json: bool,
    loc: Locale,
) -> Result<PsCliOptions, String> {
    let value_flags = ["--limit", "--search"];
    validate_flags(
        rest,
        &[
            "--orphans",
            "--cpu",
            "--json",
            "--markdown",
            "--sleep-blockers",
            "--actionable",
        ],
        &value_flags,
    )?;
    reject_unexpected_positionals(rest, &value_flags, "ps", loc)?;
    let raw_search = find_single_value_flag(rest, "--search", &value_flags, loc)?;
    let search = match raw_search.map(str::trim) {
        Some("") => return Err(i18n_cli::err_flag_missing_value("--search", loc)),
        Some(value) => value.to_owned(),
        None => String::new(),
    };
    let limit = match parse_u32_flag(rest, "--limit", 25)? {
        0 => return Err(i18n_cli::err_limit_must_be_positive(loc).to_string()),
        n => n as usize,
    };
    let json_flag = as_json || has_flag(rest, "--json");
    let as_markdown = has_flag(rest, "--markdown");
    if json_flag && as_markdown {
        return Err(i18n_cli::err_doctor_conflicting_formats(loc).to_string());
    }
    let only_orphans = has_flag(rest, "--orphans");
    let sleep_blockers = has_flag(rest, "--sleep-blockers");
    let actionable_only = has_flag(rest, "--actionable");
    if actionable_only && !sleep_blockers {
        return Err(i18n_cli::err_ps_actionable_needs_sleep_blockers(loc).to_string());
    }
    if sleep_blockers && only_orphans {
        return Err(i18n_cli::err_ps_sleep_blockers_orphans_conflict(loc).to_string());
    }
    Ok(PsCliOptions {
        only_orphans,
        sort_cpu: has_flag(rest, "--cpu"),
        as_json: json_flag,
        as_markdown,
        sleep_blockers,
        actionable_only,
        search,
        limit,
    })
}

pub(crate) fn run_cli_ps(rest: &[String], as_json: bool) -> ExitCode {
    let loc = current_locale();
    let opts = match parse_ps_options(rest, as_json, loc) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{}", e);
            return ExitCode::FAILURE;
        }
    };
    if opts.sleep_blockers {
        return cli_runtime_ext::run_cli_ps_sleep_blockers(&opts, loc);
    }
    let only_orphans = opts.only_orphans;
    let sort_cpu = opts.sort_cpu;
    let limit = opts.limit;

    let settings = AppSettings::load();
    let fast = scan_fast(&settings);
    let mut snap = sample_runtime_once(&fast.apps, &fast.startup_items, false, true);
    snap.retain_process_matches(&opts.search);

    if opts.as_markdown {
        let md = format_runtime_markdown(&snap, sort_cpu, only_orphans, limit, loc);
        cli_println!("{}", md.trim_end_matches('\n'));
        if !opts.search.is_empty() {
            cli_println!("\n> {}", ps_search_scope(loc));
        }
        return ExitCode::SUCCESS;
    }

    if sort_cpu {
        snap.families.sort_by(|a, b| {
            b.total_cpu_pct
                .total_cmp(&a.total_cpu_pct)
                .then_with(|| b.total_footprint_bytes.cmp(&a.total_footprint_bytes))
        });
        snap.orphans.sort_by(|a, b| {
            b.cpu_pct
                .total_cmp(&a.cpu_pct)
                .then_with(|| b.footprint_bytes.cmp(&a.footprint_bytes))
        });
    }

    if opts.as_json {
        snap.orphans.truncate(limit);
        if only_orphans {
            return print_json(serialize_pretty_json(&snap.orphans));
        }
        snap.families.truncate(limit);
        return print_json(serialize_pretty_json(&snap));
    }
    let mem = snap.memory;
    if !opts.search.is_empty() {
        cli_println!("{}", ps_search_scope(loc));
    }
    cli_println!(
        "{}",
        i18n_cli::ps_memory_summary(
            mem.pressure.label(),
            &format_size(mem.used_bytes),
            &format_size(mem.total_bytes),
            &format_size(mem.app_bytes),
            &format_size(mem.wired_bytes),
            &format_size(mem.compressed_bytes),
            &format_size(mem.swap_used_bytes),
            &format_size(mem.swap_total_bytes),
            loc,
        )
    );

    if only_orphans {
        if snap.orphans.is_empty() {
            let empty = if opts.search.is_empty() {
                i18n_cli::ps_no_orphans(loc)
            } else {
                pick_for(
                    loc,
                    "没有匹配的孤儿或后台进程",
                    "No matching orphan or background processes",
                )
            };
            cli_println!("{}", empty);
            return ExitCode::SUCCESS;
        }
        cli_println!("{}", i18n_cli::ps_orphans_header(snap.orphans.len(), loc));
        for o in snap.orphans.iter().take(limit) {
            let startup_tag = o
                .matched_startup_label
                .as_deref()
                .map(|l| i18n_cli::ps_startup_tag(&sanitize_terminal_text(l), loc))
                .unwrap_or_default();
            cli_println!(
                "  - PID {:<6} {:>9}  CPU {:>5.1}%  [{}] {}{} ({})",
                o.pid,
                format_size(o.footprint_bytes),
                o.cpu_pct,
                o.kind.label(),
                sanitize_terminal_text(&o.name),
                startup_tag,
                sanitize_terminal_text(&o.exe_path)
            );
        }
        return ExitCode::SUCCESS;
    }

    cli_println!(
        "{}",
        i18n_cli::ps_families_header(
            limit.min(snap.families.len()),
            snap.families.len(),
            snap.total_processes,
            loc
        )
    );
    for f in snap.families.iter().take(limit) {
        let mut tags = Vec::new();
        if f.process_count > 1 {
            tags.push(i18n_cli::ps_tag_procs(f.process_count, loc));
        }
        if f.has_rosetta {
            tags.push(i18n_cli::ps_tag_rosetta(loc).into());
        }
        if f.is_frozen() {
            tags.push(i18n_cli::ps_tag_frozen(loc).into());
        }
        let suffix = if tags.is_empty() {
            String::new()
        } else {
            format!(" ({})", tags.join(", "))
        };
        cli_println!(
            "  - {:>9}  CPU {:>5.1}%  PID {:<6} {}{}",
            format_size(f.total_footprint_bytes),
            f.total_cpu_pct,
            f.lead_pid,
            sanitize_terminal_text(&f.display_name),
            suffix
        );
    }
    ExitCode::SUCCESS
}

fn ps_search_scope(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "仅列出匹配项，内存与进程总数为整机数据。",
        "Showing matches only. Memory and total process counts are system-wide.",
    )
}

pub(crate) fn run_cli_ports(rest: &[String], as_json: bool) -> ExitCode {
    cli_runtime_ext::run_cli_ports_ext(rest, as_json)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(args: &[&str]) -> Vec<String> {
        args.iter().map(|a| (*a).to_string()).collect()
    }

    #[test]
    fn cli_ports_rejects_kill_without_port_and_invalid_port_numbers() {
        assert_eq!(run_cli_ports(&s(&["--kill"]), false), ExitCode::FAILURE);
        assert_eq!(run_cli_ports(&s(&["--force"]), true), ExitCode::FAILURE);
        assert_eq!(run_cli_ports(&s(&["0"]), false), ExitCode::FAILURE);
        assert_eq!(run_cli_ports(&s(&["99999"]), false), ExitCode::FAILURE);
        assert_eq!(run_cli_ports(&s(&["abc"]), false), ExitCode::FAILURE);
        assert_eq!(
            run_cli_ports(&s(&["3000", "8080"]), false),
            ExitCode::FAILURE
        );
        assert_eq!(run_cli_ports(&s(&["--unknown"]), false), ExitCode::FAILURE);
    }

    #[test]
    fn cli_ps_rejects_zero_limit_and_unknown_flags() {
        assert_eq!(run_cli_ps(&s(&["--limit", "0"]), false), ExitCode::FAILURE);
        assert_eq!(run_cli_ps(&s(&["--bogus"]), false), ExitCode::FAILURE);
    }

    #[test]
    fn ps_search_accepts_one_nonempty_value_with_existing_filters() {
        for loc in [Locale::ZhHans, Locale::En] {
            let opts = parse_ps_options(
                &s(&[
                    "--search",
                    " helper 进程 ",
                    "--cpu",
                    "--limit=1",
                    "--orphans",
                ]),
                false,
                loc,
            )
            .expect("orphan search");
            assert_eq!(opts.search, "helper 进程");
            assert!(opts.only_orphans && opts.sort_cpu && opts.limit == 1);
            let sleep = parse_ps_options(
                &s(&[
                    "--sleep-blockers",
                    "--actionable",
                    "--search=sync",
                    "--json",
                ]),
                false,
                loc,
            )
            .expect("sleep search");
            assert_eq!(sleep.search, "sync");
            assert!(sleep.as_json && sleep.sleep_blockers && sleep.actionable_only);
            assert_eq!(sleep.sleep_filter(), SleepBlockerFilter::Actionable);
            assert!(!sleep.empty_sleep_search(loc).starts_with('#'));
            let md = parse_ps_options(
                &s(&["--sleep-blockers", "--search=x", "--markdown"]),
                false,
                loc,
            )
            .expect("sleep markdown");
            assert_eq!(md.sleep_filter(), SleepBlockerFilter::All);
            assert!(md.empty_sleep_search(loc).starts_with("# "));
            for args in [
                s(&["--search"]),
                s(&["--search", "--limit", "3"]),
                s(&["--search=  "]),
                s(&["--search", "one", "--search=two"]),
                s(&["--search=alpha", "extra"]),
                s(&["--search=alpha", "--json", "--markdown"]),
            ] {
                assert!(parse_ps_options(&args, false, loc).is_err());
            }
            let help = crate::cli::help_text(loc);
            assert_eq!(
                help.lines()
                    .filter(|line| line.contains("appcycle ps ") && line.contains("--search"))
                    .count(),
                2
            );
        }
    }

    #[test]
    fn cli_ps_rejects_stray_targets_after_limit() {
        assert!(parse_ps_options(&s(&["1234"]), false, Locale::En).is_err());
        assert!(parse_ps_options(&s(&["--limit", "5", "1234"]), false, Locale::En).is_err());
        assert!(parse_ps_options(&s(&["--limit=5", "1234"]), false, Locale::ZhHans).is_err());
        assert!(parse_ps_options(&s(&["--limit=5", "--cpu"]), false, Locale::En).is_ok());
    }

    #[test]
    fn cli_ps_accepts_markdown_and_rejects_json_markdown_conflict() {
        let opts = parse_ps_options(
            &s(&["--orphans", "--cpu", "--markdown", "--limit", "10"]),
            false,
            Locale::En,
        )
        .expect("markdown with orphans, cpu, and limit should parse");
        assert_eq!(
            opts,
            PsCliOptions {
                only_orphans: true,
                sort_cpu: true,
                as_json: false,
                as_markdown: true,
                sleep_blockers: false,
                actionable_only: false,
                search: String::new(),
                limit: 10,
            }
        );

        let err_en = parse_ps_options(&s(&["--json", "--markdown"]), true, Locale::En)
            .expect_err("json + markdown must conflict");
        assert_eq!(err_en, i18n_cli::err_doctor_conflicting_formats(Locale::En));

        let err_zh = parse_ps_options(&s(&["--json", "--markdown"]), false, Locale::ZhHans)
            .expect_err("inline --json + --markdown must conflict");
        assert_eq!(
            err_zh,
            i18n_cli::err_doctor_conflicting_formats(Locale::ZhHans)
        );

        assert_eq!(
            run_cli_ps(&s(&["--json", "--markdown"]), true),
            ExitCode::FAILURE
        );
        assert_eq!(
            run_cli_ps(&s(&["--json", "--markdown"]), false),
            ExitCode::FAILURE
        );
    }

    #[test]
    fn cli_ps_parses_sleep_blockers_and_rejects_invalid_combinations() {
        let opts = parse_ps_options(
            &s(&[
                "--sleep-blockers",
                "--actionable",
                "--markdown",
                "--limit",
                "5",
            ]),
            false,
            Locale::En,
        )
        .expect("sleep-blockers with actionable and markdown should parse");
        assert_eq!(
            opts,
            PsCliOptions {
                only_orphans: false,
                sort_cpu: false,
                as_json: false,
                as_markdown: true,
                sleep_blockers: true,
                actionable_only: true,
                search: String::new(),
                limit: 5,
            }
        );

        assert_eq!(
            parse_ps_options(&s(&["--actionable"]), false, Locale::En)
                .expect_err("--actionable without --sleep-blockers must fail"),
            i18n_cli::err_ps_actionable_needs_sleep_blockers(Locale::En)
        );
        assert_eq!(
            parse_ps_options(
                &s(&["--sleep-blockers", "--orphans"]),
                false,
                Locale::ZhHans
            )
            .expect_err("--sleep-blockers with --orphans must conflict"),
            i18n_cli::err_ps_sleep_blockers_orphans_conflict(Locale::ZhHans)
        );
        assert_eq!(run_cli_ps(&s(&["--actionable"]), false), ExitCode::FAILURE);
    }
}
