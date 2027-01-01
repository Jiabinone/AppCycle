//! 无头 CLI 项目构建产物清理子命令：
//! `appcycle purge [--days N] [--dir <path>] [--kind <name>] [--min-mb N] [--apply] [--yes] [--json | --markdown]`。

use std::process::ExitCode;

use appcycle_core::fs_utils::{expand_home, shorten_home};
use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::project_purge::report::format_purge_markdown;
use appcycle_core::project_purge::{
    PurgeApplyReport, PurgeArtifact, PurgeArtifactKind, clean_purge_artifacts, default_purge_roots,
    scan_project_artifacts,
};
use appcycle_core::{AppSettings, format_size, serialize_pretty_json};

use crate::cli::{
    cli_println, find_single_value_flag, has_flag, parse_u32_flag, print_json,
    reject_unexpected_positionals, validate_flags,
};
use crate::i18n::{Locale, cli as i18n_cli, current_locale, pick_for};

const PURGE_BOOL_FLAGS: &[&str] = &["--apply", "--yes", "--json", "--markdown"];
const PURGE_VAL_FLAGS: &[&str] = &["--days", "--dir", "--kind", "--min-mb"];
const KIND_LIST: &str =
    "rust, node, swift, flutter, zig, python, next, gradle, pods, dist, build, web";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PurgeCliOptions {
    pub days: u32,
    pub dir: Option<String>,
    pub kinds: Vec<PurgeArtifactKind>,
    pub min_mb: u64,
    pub apply: bool,
    pub yes: bool,
    pub as_json: bool,
    pub as_markdown: bool,
}

fn parse_purge_kind_token(raw: &str) -> Option<PurgeArtifactKind> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "rust" | "cargo" | "target" | "rust-target" | "rusttarget" => {
            Some(PurgeArtifactKind::RustTarget)
        }
        "node" | "npm" | "node_modules" | "node-modules" | "nodemodules" => {
            Some(PurgeArtifactKind::NodeModules)
        }
        "python" | "py" | "venv" | ".venv" | "python-venv" | "pythonvenv" => {
            Some(PurgeArtifactKind::PythonVenv)
        }
        "next" | "nextjs" | ".next" | "next-build" | "nextbuild" => {
            Some(PurgeArtifactKind::NextBuild)
        }
        "gradle" | ".gradle" | "gradle-cache" | "gradlecache" => {
            Some(PurgeArtifactKind::GradleCache)
        }
        "pods" | "cocoapods" | "cocoapod" => Some(PurgeArtifactKind::CocoaPods),
        "dist" | "js-dist" | "jsdist" => Some(PurgeArtifactKind::JsDist),
        "build" | "build-dir" | "builddir" => Some(PurgeArtifactKind::BuildDir),
        "swift" | ".build" | "swift-build" | "swiftbuild" => Some(PurgeArtifactKind::SwiftBuild),
        "web" | "turbo" | ".turbo" | "modern-web" | "modernwebcache" => {
            Some(PurgeArtifactKind::ModernWebCache)
        }
        "flutter" | "dart" | ".dart_tool" | "dart-tool" | "darttool" => {
            Some(PurgeArtifactKind::DartTool)
        }
        "zig" | ".zig-cache" | "zig-cache" | "zig-out" | "zig-build" | "zigbuild" => {
            Some(PurgeArtifactKind::ZigBuild)
        }
        _ => None,
    }
}

pub(crate) fn parse_purge_kinds(raw: &str, loc: Locale) -> Result<Vec<PurgeArtifactKind>, String> {
    if raw.trim().is_empty() {
        return Err(match loc {
            Locale::ZhHans => format!("选项 --kind 不能为空（支持：{}）", KIND_LIST),
            Locale::En => format!("Option --kind cannot be empty (supported: {})", KIND_LIST),
        });
    }
    let mut out = Vec::new();
    for part in raw.split(',') {
        let Some(kind) = parse_purge_kind_token(part.trim()) else {
            let safe = sanitize_terminal_text(part);
            return Err(match loc {
                Locale::ZhHans => {
                    format!("无效的 --kind 生态类型 \"{}\"（支持：{}）", safe, KIND_LIST)
                }
                Locale::En => format!(
                    "Invalid --kind value \"{}\" (supported: {})",
                    safe, KIND_LIST
                ),
            });
        };
        if !out.contains(&kind) {
            out.push(kind);
        }
    }
    Ok(out)
}

fn parse_purge_kinds_from_args(
    args: &[String],
    loc: Locale,
) -> Result<Vec<PurgeArtifactKind>, String> {
    let (mut out, mut i) = (Vec::new(), 0);
    while i < args.len() {
        let cur = args[i].as_str();
        let raw_val = if cur == "--kind" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| i18n_cli::err_flag_missing_value("--kind", loc))?;
            i += 2;
            Some(val.as_str())
        } else if let Some(val) = cur.strip_prefix("--kind=") {
            i += 1;
            Some(val)
        } else {
            i += if PURGE_VAL_FLAGS.contains(&cur) { 2 } else { 1 };
            None
        };
        if let Some(raw) = raw_val {
            for kind in parse_purge_kinds(raw, loc)? {
                if !out.contains(&kind) {
                    out.push(kind);
                }
            }
        }
    }
    Ok(out)
}

pub(crate) fn parse_purge_options(
    rest: &[String],
    as_json: bool,
    loc: Locale,
) -> Result<PurgeCliOptions, String> {
    validate_flags(rest, PURGE_BOOL_FLAGS, PURGE_VAL_FLAGS)?;
    reject_unexpected_positionals(rest, PURGE_VAL_FLAGS, "purge", loc)?;

    let days = parse_u32_flag(rest, "--days", 14)?;
    let min_mb = parse_u32_flag(rest, "--min-mb", 0)? as u64;
    let dir = match find_single_value_flag(rest, "--dir", PURGE_VAL_FLAGS, loc)? {
        Some(raw) if raw.trim().is_empty() => {
            return Err(
                pick_for(loc, "选项 --dir 不能为空", "Option --dir cannot be empty").to_string(),
            );
        }
        Some(raw) => Some(raw.trim().to_string()),
        None => None,
    };
    let kinds = parse_purge_kinds_from_args(rest, loc)?;
    let json_flag = as_json || has_flag(rest, "--json");
    let as_markdown = has_flag(rest, "--markdown");
    if json_flag && as_markdown {
        return Err(i18n_cli::err_doctor_conflicting_formats(loc).to_string());
    }
    let (apply, yes) = (has_flag(rest, "--apply"), has_flag(rest, "--yes"));
    if apply && as_markdown {
        return Err(pick_for(
            loc,
            "选项 --apply 与 --markdown 不能同时使用",
            "Options --apply and --markdown cannot be used together",
        )
        .to_string());
    }
    Ok(PurgeCliOptions {
        days,
        dir,
        kinds,
        min_mb,
        apply,
        yes,
        as_json: json_flag,
        as_markdown,
    })
}

pub(crate) fn resolve_purge_roots(
    dir: Option<&str>,
    settings: &AppSettings,
    loc: Locale,
) -> Result<Vec<String>, String> {
    if let Some(raw) = dir {
        let expanded = expand_home(raw.trim());
        if !expanded.is_dir() {
            let safe = sanitize_terminal_text(raw);
            return Err(match loc {
                Locale::ZhHans => format!("指定的扫描目录不存在或不是文件夹：{}", safe),
                Locale::En => format!(
                    "Specified scan directory does not exist or is not a folder: {}",
                    safe
                ),
            });
        }
        return Ok(vec![shorten_home(&expanded)]);
    }
    Ok(if settings.purge_roots.is_empty() {
        default_purge_roots()
    } else {
        settings.purge_roots.clone()
    })
}

pub(crate) fn filter_purge_items(
    items: &[PurgeArtifact],
    kinds: &[PurgeArtifactKind],
    min_mb: u64,
) -> Vec<PurgeArtifact> {
    let min_bytes = min_mb.saturating_mul(1024 * 1024);
    items
        .iter()
        .filter(|i| (kinds.is_empty() || kinds.contains(&i.kind)) && i.size_bytes >= min_bytes)
        .cloned()
        .collect()
}

pub(crate) fn validate_purge_apply_safety(
    days: u32,
    apply: bool,
    yes: bool,
    use_trash: bool,
    loc: Locale,
) -> Result<(), String> {
    if apply && (days == 0 || !use_trash) && !yes {
        return Err(i18n_cli::err_purge_safety_block(!use_trash, loc));
    }
    Ok(())
}

fn format_active_filters(opts: &PurgeCliOptions, loc: Locale) -> Option<String> {
    let mut parts = Vec::new();
    if !opts.kinds.is_empty() {
        let labels = opts
            .kinds
            .iter()
            .map(|k| k.label())
            .collect::<Vec<_>>()
            .join(", ");
        parts.push(match loc {
            Locale::ZhHans => format!("类型: {}", labels),
            Locale::En => format!("Kind: {}", labels),
        });
    }
    if opts.min_mb > 0 {
        parts.push(match loc {
            Locale::ZhHans => format!("体积 ≥ {} MB", opts.min_mb),
            Locale::En => format!("Size ≥ {} MB", opts.min_mb),
        });
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

pub(crate) fn run_cli_purge(rest: &[String], as_json: bool) -> ExitCode {
    let loc = current_locale();
    let opts = match parse_purge_options(rest, as_json, loc) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{}", sanitize_terminal_text(&e));
            return ExitCode::FAILURE;
        }
    };
    let settings = AppSettings::load();
    if let Err(e) =
        validate_purge_apply_safety(opts.days, opts.apply, opts.yes, settings.use_trash, loc)
    {
        eprintln!("{}", sanitize_terminal_text(&e));
        return ExitCode::FAILURE;
    }
    let roots = match resolve_purge_roots(opts.dir.as_deref(), &settings, loc) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{}", sanitize_terminal_text(&e));
            return ExitCode::FAILURE;
        }
    };

    let raw_items = scan_project_artifacts(&roots, opts.days);
    let items = filter_purge_items(&raw_items, &opts.kinds, opts.min_mb);
    if opts.apply {
        let (cleaned, reclaimed, errors) =
            clean_purge_artifacts(&items, &roots, settings.use_trash);
        if opts.as_json {
            let payload = PurgeApplyReport {
                cleaned,
                reclaimed_bytes: reclaimed,
                errors: errors.clone(),
            };
            let code = print_json(serialize_pretty_json(&payload));
            return if !errors.is_empty() {
                ExitCode::FAILURE
            } else {
                code
            };
        }
        cli_println!(
            failed = !errors.is_empty(),
            "{}",
            i18n_cli::purge_applied_summary(cleaned, &format_size(reclaimed), errors.len(), loc)
        );
        for err in &errors {
            eprintln!("  ! {}", sanitize_terminal_text(err));
        }
        return if errors.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    if opts.as_json {
        return print_json(serialize_pretty_json(&items));
    }
    if opts.as_markdown {
        let md = format_purge_markdown(&items, &roots, loc);
        cli_println!("{}", md.trim_end_matches('\n'));
        return ExitCode::SUCCESS;
    }
    let total: u64 = items.iter().map(|i| i.size_bytes).sum();
    cli_println!(
        "{}",
        i18n_cli::purge_preview_header(&roots, items.len(), opts.days, &format_size(total), loc)
    );
    if let Some(filter_line) = format_active_filters(&opts, loc) {
        cli_println!("  [{}]", filter_line);
    }
    for item in items.iter().take(30) {
        cli_println!(
            "  - {:>9}  [{}]  {}  ({})",
            format_size(item.size_bytes),
            item.kind.label(),
            sanitize_terminal_text(&item.artifact_path),
            sanitize_terminal_text(&item.age_label)
        );
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vec_s(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    fn mk_art(id: usize, kind: PurgeArtifactKind, size_mb: u64) -> PurgeArtifact {
        PurgeArtifact {
            id,
            project_name: format!("proj-{id}"),
            project_dir: format!("~/Projects/proj-{id}"),
            artifact_path: format!("~/Projects/proj-{id}/{}", kind.dir_name()),
            kind,
            size_bytes: size_mb * 1024 * 1024,
            inactive_days: 30,
            age_label: "30 days ago".into(),
            selected: true,
        }
    }

    #[test]
    fn parse_purge_kinds_supports_single_comma_multi_and_rejects_invalid() {
        assert_eq!(
            parse_purge_kinds("rust", Locale::En),
            Ok(vec![PurgeArtifactKind::RustTarget])
        );
        let all = parse_purge_kinds(
            "rust,node,swift,flutter,zig,python,next,gradle,pods,dist,build,web,rust",
            Locale::ZhHans,
        )
        .expect("all kinds");
        assert_eq!(all.len(), 12);
        assert!(
            all.contains(&PurgeArtifactKind::RustTarget)
                && all.contains(&PurgeArtifactKind::ModernWebCache)
        );
        assert!(parse_purge_kinds("java", Locale::En).is_err());
        assert!(parse_purge_kinds("rust,", Locale::En).is_err());
        assert!(parse_purge_kinds("", Locale::En).is_err());
    }

    #[test]
    fn missing_purge_directory_cannot_turn_on_apply_or_confirmation() {
        let parse = |args: &[&str]| parse_purge_options(&vec_s(args), false, Locale::En);
        assert!(parse(&["--dir", "--apply"]).is_err());
        assert!(parse(&["--days=0", "--apply", "--dir", "--yes"]).is_err());
        let literal = parse(&["--dir=--apply"]).expect("literal directory");
        assert_eq!(literal.dir.as_deref(), Some("--apply"));
        assert!(!literal.apply && !literal.yes);
    }

    #[test]
    fn parse_purge_options_enforces_format_conflicts_and_flags() {
        assert!(parse_purge_options(&vec_s(&["--json", "--markdown"]), false, Locale::En).is_err());
        assert!(
            parse_purge_options(&vec_s(&["--apply", "--markdown"]), false, Locale::En).is_err()
        );
        assert!(parse_purge_options(&vec_s(&["--min-mb", "abc"]), false, Locale::En).is_err());
        assert!(parse_purge_options(&vec_s(&["--dir", "   "]), false, Locale::En).is_err());
        assert!(
            parse_purge_options(&vec_s(&["--dir", "/tmp", "--dir=/var"]), false, Locale::En)
                .is_err()
        );
        assert!(parse_purge_options(&vec_s(&["extra"]), false, Locale::En).is_err());
        let opts = parse_purge_options(
            &vec_s(&[
                "--days=7",
                "--dir=/tmp",
                "--kind",
                "rust,node",
                "--kind=zig",
                "--min-mb=150",
                "--markdown",
            ]),
            false,
            Locale::En,
        )
        .expect("valid");
        assert_eq!(opts.days, 7);
        assert_eq!(opts.dir.as_deref(), Some("/tmp"));
        assert_eq!(
            opts.kinds,
            vec![
                PurgeArtifactKind::RustTarget,
                PurgeArtifactKind::NodeModules,
                PurgeArtifactKind::ZigBuild
            ]
        );
        assert_eq!(opts.min_mb, 150);
        assert!(opts.as_markdown && !opts.as_json);
    }

    #[test]
    fn filter_purge_items_filters_by_kind_and_min_mb() {
        let items = vec![
            mk_art(1, PurgeArtifactKind::RustTarget, 50),
            mk_art(2, PurgeArtifactKind::RustTarget, 250),
            mk_art(3, PurgeArtifactKind::NodeModules, 300),
            mk_art(4, PurgeArtifactKind::SwiftBuild, 400),
        ];
        let filtered = filter_purge_items(
            &items,
            &[
                PurgeArtifactKind::RustTarget,
                PurgeArtifactKind::NodeModules,
            ],
            200,
        );
        assert_eq!(
            filtered.iter().map(|i| i.id).collect::<Vec<_>>(),
            vec![2, 3]
        );
        let all_min = filter_purge_items(&items, &[], 300);
        assert_eq!(all_min.iter().map(|i| i.id).collect::<Vec<_>>(), vec![3, 4]);
    }

    #[test]
    fn resolve_purge_roots_validates_custom_dir_existence() {
        let settings = AppSettings::default();
        let nonexistent = "/tmp/appcycle-nonexistent-purge-dir-xyz-99999";
        let err =
            resolve_purge_roots(Some(nonexistent), &settings, Locale::En).expect_err("missing dir");
        assert!(err.contains(nonexistent));
        let temp_dir = std::env::temp_dir();
        let temp_str = temp_dir.to_string_lossy().into_owned();
        assert_eq!(
            resolve_purge_roots(Some(&temp_str), &settings, Locale::En)
                .expect("dir")
                .len(),
            1
        );
        let file_path = temp_dir.join("appcycle-purge-not-a-dir.txt");
        std::fs::write(&file_path, b"x").expect("write");
        let file_err =
            resolve_purge_roots(Some(&file_path.to_string_lossy()), &settings, Locale::En);
        let _ = std::fs::remove_file(&file_path);
        assert!(file_err.is_err());
    }

    #[test]
    fn validate_purge_apply_safety_blocks_days_zero_or_permanent_without_yes() {
        assert!(validate_purge_apply_safety(0, true, false, true, Locale::En).is_err());
        assert!(validate_purge_apply_safety(14, true, false, false, Locale::ZhHans).is_err());
        assert!(validate_purge_apply_safety(0, true, true, false, Locale::En).is_ok());
        assert!(validate_purge_apply_safety(14, true, false, true, Locale::En).is_ok());
        assert!(validate_purge_apply_safety(0, false, false, false, Locale::En).is_ok());
    }

    #[test]
    fn format_active_filters_formats_bilingual_summary() {
        let opts = PurgeCliOptions {
            days: 14,
            dir: None,
            kinds: vec![PurgeArtifactKind::RustTarget, PurgeArtifactKind::ZigBuild],
            min_mb: 256,
            apply: false,
            yes: false,
            as_json: false,
            as_markdown: false,
        };
        let en = format_active_filters(&opts, Locale::En).expect("en");
        assert!(en.contains("Kind: Rust target") && en.contains("Size ≥ 256 MB"));
        let zh = format_active_filters(&opts, Locale::ZhHans).expect("zh");
        assert!(zh.contains("类型: Rust target") && zh.contains("体积 ≥ 256 MB"));
    }
}
