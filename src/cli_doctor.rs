//! 全机健康体检，支持按最低健康分和诊断严重度设置退出码。

use std::process::ExitCode;

use appcycle_core::doctor::{
    DoctorReport, DoctorSeverity, memory_pressure_label_for, render_doctor_markdown,
    run_system_doctor,
};
use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::{AppSettings, format_size, serialize_pretty_json};

use crate::cli::{
    cli_println, has_flag, parse_u32_flag, print_json, reject_unexpected_positionals,
    validate_flags,
};
use crate::i18n::{Locale, cli as i18n_cli, current_locale};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DoctorCliOptions {
    pub as_json: bool,
    pub as_markdown: bool,
    pub strict: bool,
    pub fail_on_warning: bool,
    pub min_score: u32,
}

pub(crate) fn parse_doctor_options(
    rest: &[String],
    loc: Locale,
) -> Result<DoctorCliOptions, String> {
    let flags = ["--json", "--markdown", "--strict", "--fail-on-warning"];
    let values = ["--min-score"];
    validate_flags(rest, &flags, &values)?;
    reject_unexpected_positionals(rest, &values, "doctor", loc)?;
    let min_score = parse_u32_flag(rest, "--min-score", 0)?;
    if min_score > 100 {
        return Err(i18n_cli::err_doctor_score_range(loc).to_string());
    }
    let as_json = has_flag(rest, "--json");
    let as_markdown = has_flag(rest, "--markdown");
    if as_json && as_markdown {
        return Err(i18n_cli::err_doctor_conflicting_formats(loc).to_string());
    }
    Ok(DoctorCliOptions {
        as_json,
        as_markdown,
        strict: has_flag(rest, "--strict"),
        fail_on_warning: has_flag(rest, "--fail-on-warning"),
        min_score,
    })
}

fn doctor_exit_code(report: &DoctorReport, opts: DoctorCliOptions) -> ExitCode {
    if u32::from(report.score) < opts.min_score {
        return ExitCode::FAILURE;
    }
    if report.findings.iter().any(|f| match f.severity {
        DoctorSeverity::Critical => opts.strict || opts.fail_on_warning,
        DoctorSeverity::Warning => opts.fail_on_warning,
        DoctorSeverity::Info => false,
    }) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// 三种输出格式都先写完整报告，再应用同一组退出规则。
pub(crate) fn run_cli_doctor(rest: &[String], _as_json: bool) -> ExitCode {
    let loc = current_locale();
    let opts = match parse_doctor_options(rest, loc) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{}", e);
            return ExitCode::FAILURE;
        }
    };

    let settings = AppSettings::load();
    let report = run_system_doctor(&settings);
    let failed = doctor_exit_code(&report, opts) != ExitCode::SUCCESS;
    crate::cli::report_exit(print_doctor_report(&report, opts, loc), failed)
}

fn print_doctor_report(report: &DoctorReport, opts: DoctorCliOptions, loc: Locale) -> ExitCode {
    if opts.as_json {
        return print_json(serialize_pretty_json(report));
    }

    if opts.as_markdown {
        cli_println!("{}", render_doctor_markdown(report, loc));
        return ExitCode::SUCCESS;
    }

    cli_println!(
        "{}",
        i18n_cli::doctor_header(
            report.score,
            report.score_label(loc),
            &sanitize_terminal_text(&report.generated_at),
            loc
        )
    );
    let m = &report.metrics;
    cli_println!(
        "{}",
        i18n_cli::doctor_metrics_line_storage(
            &m.volume_text(loc, true),
            &report.snapshot_count_text(loc),
            &format_size(m.cleanable_bytes),
            loc
        )
    );
    cli_println!(
        "{}",
        i18n_cli::doctor_metrics_line_system(
            m.app_count,
            m.duplicate_app_groups,
            memory_pressure_label_for(m.memory_pressure, loc),
            m.orphan_process_count,
            m.broken_startup_count,
            m.fda_granted,
            loc
        )
    );

    if report.findings.is_empty() {
        cli_println!("{}", m.no_findings_summary(loc));
    } else {
        cli_println!(
            "{}",
            i18n_cli::doctor_findings_header(report.findings.len(), loc)
        );
        for f in &report.findings {
            let ded = if f.deduction > 0 {
                format!(" -{}", f.deduction)
            } else {
                String::new()
            };
            cli_println!(
                "  - [{}|{}{}] {} — {}",
                f.severity.label_for(loc),
                f.category.label_for(loc),
                ded,
                sanitize_terminal_text(&f.title),
                sanitize_terminal_text(&f.detail)
            );
            if let Some(cmd) = &f.suggested_command {
                cli_println!(
                    "{}",
                    i18n_cli::doctor_suggested_cmd(&sanitize_terminal_text(cmd), loc)
                );
            }
        }
    }

    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::doctor::{DoctorInput, evaluate_doctor_report};
    use appcycle_core::proc_ffi::MemoryPressure;

    fn vec_s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn doctor_flag_validation_rejects_unknown_conflict_and_positionals() {
        assert_eq!(
            parse_doctor_options(&vec_s(&[]), Locale::En),
            Ok(DoctorCliOptions {
                as_json: false,
                as_markdown: false,
                strict: false,
                fail_on_warning: false,
                min_score: 0,
            })
        );
        assert_eq!(
            parse_doctor_options(&vec_s(&["--json", "--strict"]), Locale::En),
            Ok(DoctorCliOptions {
                as_json: true,
                as_markdown: false,
                strict: true,
                fail_on_warning: false,
                min_score: 0,
            })
        );
        assert_eq!(
            parse_doctor_options(&vec_s(&["--markdown"]), Locale::ZhHans),
            Ok(DoctorCliOptions {
                as_json: false,
                as_markdown: true,
                strict: false,
                fail_on_warning: false,
                min_score: 0,
            })
        );

        assert!(parse_doctor_options(&vec_s(&["--json", "--markdown"]), Locale::En).is_err());
        assert!(parse_doctor_options(&vec_s(&["--json", "--markdown"]), Locale::ZhHans).is_err());
        assert!(parse_doctor_options(&vec_s(&["--unknown"]), Locale::En).is_err());
        assert!(parse_doctor_options(&vec_s(&["extra-arg"]), Locale::En).is_err());
    }

    #[test]
    fn doctor_min_score_accepts_both_forms_and_rejects_invalid_thresholds() {
        for loc in [Locale::En, Locale::ZhHans] {
            let parse = |args: &[&str]| parse_doctor_options(&vec_s(args), loc);
            assert_eq!(parse(&["--min-score", "0"]), parse(&[]));
            let max = parse(&["--markdown", "--min-score=100"]).expect("maximum");
            assert!(max.as_markdown);
            assert_eq!(max.min_score, 100);
            assert_eq!(
                parse(&["--min-score=101"]).unwrap_err(),
                i18n_cli::err_doctor_score_range(loc)
            );
            assert!(parse(&["--min-score"]).is_err());
            assert!(parse(&["--min-score", "--json"]).is_err());
            assert!(parse(&["--min-score=-1"]).is_err());
            assert!(parse(&["--min-score=9.5"]).is_err());
            assert!(parse(&["--min-score=80", "--min-score", "90"]).is_err());
            assert!(parse(&["--min-score", "80", "extra"]).is_err());
            assert!(i18n_cli::help_text("test", loc).contains("--min-score N"));
        }
    }

    #[test]
    fn doctor_score_floor_is_inclusive_and_combines_with_severity() {
        let input = DoctorInput {
            apfs_snapshot_count: 8,
            fda_granted: true,
            ..DoctorInput::default()
        };
        let report = evaluate_doctor_report(&input, Locale::En);
        assert_eq!(report.score, 90);
        let exit = |args: &[&str]| {
            let opts = parse_doctor_options(&vec_s(args), Locale::En).expect("valid options");
            doctor_exit_code(&report, opts)
        };
        assert_eq!(exit(&["--min-score", "90", "--json"]), ExitCode::SUCCESS);
        assert_eq!(exit(&["--min-score=91", "--strict"]), ExitCode::FAILURE);
        assert_eq!(exit(&["--min-score=89", "--markdown"]), ExitCode::SUCCESS);
        assert_eq!(
            exit(&["--min-score=89", "--fail-on-warning"]),
            ExitCode::FAILURE
        );
    }

    #[test]
    fn storage_output_distinguishes_unknown_full_and_healthy_volumes() {
        for (loc, unknown, partial) in [
            (Locale::ZhHans, "未知", "已检查"),
            (Locale::En, "Unavailable", "completed checks"),
        ] {
            let input = DoctorInput {
                fda_granted: true,
                ..DoctorInput::default()
            };
            let report = evaluate_doctor_report(&input, loc);
            let storage = |r: &DoctorReport| {
                let volume = r.metrics.volume_text(loc, true);
                let count = r.snapshot_count_text(loc);
                i18n_cli::doctor_metrics_line_storage(&volume, &count, "0 B", loc)
            };
            let line = storage(&report);
            assert!(report.has_partial_results());
            assert_ne!(report.score_label(loc), report.grade.label_for(loc));
            assert!(line.contains(unknown) && !line.contains('%'));
            assert!(report.findings.is_empty());
            let md = render_doctor_markdown(&report, loc);
            assert!(md.contains(unknown) && md.contains(partial));
            assert!(!md.contains("0.0%"));

            let full = DoctorInput {
                volume_total_bytes: 500 * 1024 * 1024 * 1024,
                ..input
            };
            let report = evaluate_doctor_report(&full, loc);
            assert!(!report.has_partial_results());
            assert!(storage(&report).contains("0.0%"));
            assert_eq!(report.findings[0].id, "disk_low_free");
            let normal = DoctorInput {
                volume_available_bytes: full.volume_total_bytes / 2,
                ..full
            };
            let report = evaluate_doctor_report(&normal, loc);
            assert!(report.findings.is_empty());
            assert!(storage(&report).contains("50.0%"));
            assert!(render_doctor_markdown(&report, loc).contains("50.0%"));
        }
    }

    #[test]
    fn doctor_strict_exit_code_fails_only_when_critical_present() {
        let normal = parse_doctor_options(&[], Locale::En).expect("default");
        let strict = parse_doctor_options(&vec_s(&["--strict"]), Locale::En).expect("strict");
        let warnings =
            parse_doctor_options(&vec_s(&["--fail-on-warning"]), Locale::ZhHans).expect("warnings");
        let both = parse_doctor_options(&vec_s(&["--strict", "--fail-on-warning"]), Locale::En)
            .expect("both");
        let mut warning_only = DoctorInput {
            volume_available_bytes: 200 * 1024 * 1024 * 1024,
            volume_total_bytes: 500 * 1024 * 1024 * 1024,
            apfs_snapshot_count: 9,
            fda_granted: true,
            generated_at: "2026-12-31 20:00:00".to_string(),
            ..DoctorInput::default()
        };
        let warn_report = evaluate_doctor_report(&warning_only, Locale::En);
        assert_eq!(doctor_exit_code(&warn_report, normal), ExitCode::SUCCESS);
        assert_eq!(doctor_exit_code(&warn_report, strict), ExitCode::SUCCESS);

        assert_eq!(doctor_exit_code(&warn_report, warnings), ExitCode::FAILURE);
        assert_eq!(doctor_exit_code(&warn_report, both), ExitCode::FAILURE);

        warning_only.apfs_snapshot_count = 4;
        let info = evaluate_doctor_report(&warning_only, Locale::En);
        assert_eq!(doctor_exit_code(&info, warnings), ExitCode::SUCCESS);

        warning_only.memory_pressure = MemoryPressure::Critical;
        let crit_report = evaluate_doctor_report(&warning_only, Locale::En);
        assert_eq!(doctor_exit_code(&crit_report, normal), ExitCode::SUCCESS);
        assert_eq!(doctor_exit_code(&crit_report, warnings), ExitCode::FAILURE);
        assert_eq!(doctor_exit_code(&crit_report, strict), ExitCode::FAILURE);
    }
}
