//! 空间透视目录概况与目录树大文件排行。

use std::process::ExitCode;

use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::space_lens::breakdown::{
    SpaceTopFile, format_top_files_markdown, scan_dir_top_files,
};
use appcycle_core::space_lens::{format_space_snapshot_markdown, scan_space_directory};
use appcycle_core::{format_size, serialize_pretty_json};

use crate::cli::{cli_println, find_single_value_flag, has_flag, print_json, validate_flags};
use crate::i18n::{Locale, cli as i18n_cli, current_locale, pick_for};

struct SpaceOptions {
    root: String,
    limit: Option<usize>,
    json: bool,
    markdown: bool,
}

fn parse_options(rest: &[String], loc: Locale) -> Result<SpaceOptions, String> {
    let values = ["--top-files"];
    validate_flags(rest, &["--json", "--markdown"], &values)?;
    let json = has_flag(rest, "--json");
    let markdown = has_flag(rest, "--markdown");
    if json && markdown {
        return Err(i18n_cli::err_doctor_conflicting_formats(loc).into());
    }
    let limit = match find_single_value_flag(rest, "--top-files", &values, loc)? {
        None => None,
        Some(raw) => match raw.parse::<usize>() {
            Ok(n @ 1..=100) => Some(n),
            _ => {
                return Err(pick_for(
                    loc,
                    "--top-files 必须是 1 到 100 之间的整数",
                    "--top-files must be an integer from 1 to 100",
                )
                .into());
            }
        },
    };

    let mut root = None;
    let mut args = rest.iter().map(String::as_str);
    while let Some(arg) = args.next() {
        if arg == "--top-files" {
            // 独立指定的数量已经过校验，不能把它当作目录。
            let _ = args.next();
        } else if !arg.starts_with('-') {
            if root.is_some() {
                return Err(i18n_cli::err_space_too_many_args(loc).into());
            }
            root = Some(arg);
        }
    }
    Ok(SpaceOptions {
        root: root.unwrap_or("~").to_string(),
        limit,
        json,
        markdown,
    })
}

fn print_markdown(report: &str) -> ExitCode {
    for line in report.lines() {
        cli_println!("{}", sanitize_terminal_text(line));
    }
    ExitCode::SUCCESS
}

fn print_top_files(files: &[SpaceTopFile], root: &str, loc: Locale) -> ExitCode {
    let label = pick_for(loc, "大文件排行", "Largest files");
    let directory = sanitize_terminal_text(root);
    cli_println!("{label} ({}) · {directory}", files.len());
    for file in files {
        let tag = if file.protected {
            pick_for(loc, " [受保护]", " [Protected]")
        } else {
            ""
        };
        cli_println!(
            "  - {:>9}  [{}]  {}{tag}",
            format_size(file.size_bytes),
            file.category.label_for(loc),
            sanitize_terminal_text(&file.rel_path)
        );
    }
    ExitCode::SUCCESS
}

fn error(message: &str) -> ExitCode {
    eprintln!("{}", sanitize_terminal_text(message));
    ExitCode::FAILURE
}

pub(super) fn run_cli_space(rest: &[String]) -> ExitCode {
    let loc = current_locale();
    let opts = match parse_options(rest, loc) {
        Ok(opts) => opts,
        Err(e) => return error(&e),
    };
    if let Some(limit) = opts.limit {
        let files = match scan_dir_top_files(&opts.root, limit) {
            Ok(files) => files,
            Err(e) => return error(&e),
        };
        if opts.json {
            return print_json(serialize_pretty_json(&files));
        }
        if opts.markdown {
            return print_markdown(&format_top_files_markdown(&opts.root, &files, loc));
        }
        return print_top_files(&files, &opts.root, loc);
    }

    let snap = match scan_space_directory(&opts.root) {
        Ok(snap) => snap,
        Err(e) => return error(&e),
    };
    if opts.json {
        return print_json(serialize_pretty_json(&snap));
    }
    if opts.markdown {
        return print_markdown(&format_space_snapshot_markdown(&snap, loc));
    }
    cli_println!(
        "{}",
        i18n_cli::space_header(
            &sanitize_terminal_text(&snap.root_path),
            &format_size(snap.total_bytes),
            loc
        )
    );
    for entry in snap.entries.iter().take(20) {
        cli_println!(
            "  - {:>9} ({:>4.1}%)  {}",
            format_size(entry.size_bytes),
            entry.ratio * 100.0,
            sanitize_terminal_text(&entry.name)
        );
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<SpaceOptions, String> {
        let args: Vec<_> = args.iter().map(|arg| (*arg).to_string()).collect();
        parse_options(&args, Locale::En)
    }

    #[test]
    fn space_accepts_both_limit_forms_without_consuming_the_path() {
        let default = parse(&[]).expect("default");
        assert_eq!(default.root, "~");
        assert_eq!(default.limit, None);
        let args = ["--top-files", "12", "/tmp/Two Words", "--json"];
        let files = parse(&args).expect("files");
        assert_eq!(files.limit, Some(12));
        assert_eq!(files.root, "/tmp/Two Words");
        assert!(files.json);
        let md = parse(&[".", "--markdown", "--top-files=100"]).expect("markdown");
        assert_eq!(md.limit, Some(100));
        assert_eq!(md.root, ".");
        assert!(md.markdown);
        assert!(parse(&["--markdown"]).expect("overview").limit.is_none());
    }

    #[test]
    fn space_rejects_ambiguous_scopes_and_invalid_limits() {
        assert!(parse(&["a", "b"]).is_err());
        assert!(parse(&["--json", "--markdown"]).is_err());
        assert!(parse(&["--top-files"]).is_err());
        assert!(parse(&["--top-files", "--json"]).is_err());
        assert!(parse(&["--top-files=1", "--top-files", "2"]).is_err());
        for bad in ["", "-1", "0", "101", "1.5", "NaN"] {
            assert!(parse(&["--top-files", bad]).is_err());
        }
        assert!(parse(&["--apply"]).is_err());
    }
}
