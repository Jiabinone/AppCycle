//! 运行监控「一键减负批量冻结」候选筛选引擎与单进程只读深度检视器（命令行参数 / 工作目录 / 运行时长）。

use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::fs_utils::shorten_home;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::plist_safe::sanitize_terminal_text;
use crate::proc_ffi::{
    is_critical_protected_process, is_input_method_process, is_protected_bundle_or_app_name,
    query_pid_live_identity_full, query_proc_cwd,
};
use crate::runtime::{AppFamilyUsage, RuntimeSnapshot};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeavyFreezeCandidate {
    pub family_key: String,
    pub display_name: String,
    pub footprint_bytes: u64,
    pub process_count: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeavyFreezePlan {
    pub candidates: Vec<HeavyFreezeCandidate>,
    pub total_footprint_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessInspectDetail {
    pub pid: u32,
    pub ppid: u32,
    pub user: String,
    pub elapsed: String,
    pub exe_path: String,
    pub cwd: String,
    pub command_line: String,
}

fn is_appcycle_self_family(fam: &AppFamilyUsage) -> bool {
    let my_pid = std::process::id();
    fam.display_name.trim().eq_ignore_ascii_case("AppCycle")
        || fam
            .bundle_id
            .as_deref()
            .is_some_and(|b| b.trim().eq_ignore_ascii_case("com.appcycle.desktop"))
        || fam
            .app_path
            .as_deref()
            .is_some_and(|p| p.trim_end_matches('/').ends_with("/AppCycle.app"))
        || fam
            .family_key
            .trim_end_matches('/')
            .ends_with("/AppCycle.app")
        || fam.members.iter().any(|m| {
            m.pid == my_pid
                || m.exe_path
                    .trim()
                    .ends_with("/AppCycle.app/Contents/MacOS/AppCycle")
        })
}

fn is_family_eligible_for_heavy_freeze(fam: &AppFamilyUsage, min_bytes: u64) -> bool {
    if fam.is_protected || fam.is_frozen() || !fam.is_user_owned {
        return false;
    }
    if fam.process_count == 0
        || fam.members.is_empty()
        || !fam.members.iter().any(|m| m.start_tvsec > 0)
    {
        return false;
    }
    if fam.total_footprint_bytes < min_bytes {
        return false;
    }
    if is_appcycle_self_family(fam)
        || is_protected_bundle_or_app_name(
            fam.bundle_id.as_deref().unwrap_or(""),
            &fam.display_name,
        )
    {
        return false;
    }
    !fam.members.iter().any(|m| {
        is_input_method_process(&m.exe_path)
            || is_critical_protected_process(m.pid, &m.exe_path, &m.name)
    })
}

/// 从运行态快照中筛选可安全批量冻结的高内存非核心应用家族。
pub fn select_heavy_freeze_candidates(
    snapshot: &RuntimeSnapshot,
    min_bytes: u64,
    max_count: usize,
) -> HeavyFreezePlan {
    if max_count == 0 {
        return HeavyFreezePlan::default();
    }
    let mut candidates: Vec<HeavyFreezeCandidate> = snapshot
        .families
        .iter()
        .filter(|fam| is_family_eligible_for_heavy_freeze(fam, min_bytes))
        .map(|fam| HeavyFreezeCandidate {
            family_key: fam.family_key.clone(),
            display_name: fam.display_name.clone(),
            footprint_bytes: fam.total_footprint_bytes,
            process_count: fam.process_count,
        })
        .collect();

    candidates.sort_by(|a, b| {
        b.footprint_bytes
            .cmp(&a.footprint_bytes)
            .then_with(|| a.display_name.cmp(&b.display_name))
            .then_with(|| a.family_key.cmp(&b.family_key))
    });
    candidates.truncate(max_count);

    let total_footprint_bytes = candidates
        .iter()
        .fold(0u64, |acc, c| acc.saturating_add(c.footprint_bytes));

    HeavyFreezePlan {
        candidates,
        total_footprint_bytes,
    }
}

fn split_ws_token(input: &str) -> Option<(&str, &str)> {
    let s = input.trim_start();
    if s.is_empty() {
        return None;
    }
    match s.find(char::is_whitespace) {
        Some(idx) => Some((&s[..idx], s[idx..].trim_start())),
        None => Some((s, "")),
    }
}

/// 解析 `/bin/ps -p <pid> -o ppid=,user=,etime=,command=` 的单行输出（纯函数）。
pub fn parse_ps_inspect_line(
    pid: u32,
    line: &str,
    exe_path: String,
    cwd: String,
) -> Option<ProcessInspectDetail> {
    if pid == 0 {
        return None;
    }
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let (ppid_tok, rest) = split_ws_token(trimmed)?;
    let ppid = ppid_tok.parse::<u32>().ok()?;
    let (user_tok, rest) = split_ws_token(rest)?;
    let (elapsed_tok, cmd_rest) = split_ws_token(rest)?;
    let command_line = sanitize_terminal_text(cmd_rest.trim());
    if user_tok.is_empty() || elapsed_tok.is_empty() || command_line.is_empty() {
        return None;
    }
    Some(ProcessInspectDetail {
        pid,
        ppid,
        user: sanitize_terminal_text(user_tok),
        elapsed: sanitize_terminal_text(elapsed_tok),
        exe_path: sanitize_terminal_text(exe_path.trim()),
        cwd: sanitize_terminal_text(cwd.trim()),
        command_line,
    })
}

/// 通过纯只读 `/bin/ps` 与内核 `query_proc_cwd` 采集指定 PID 的命令行参数、工作目录与运行时长。
pub fn inspect_process_detail(
    pid: u32,
    fallback_exe: &str,
) -> Result<ProcessInspectDetail, String> {
    let loc = current_locale();
    if pid <= 1 {
        return Err(pick_for(loc, "无效的进程 PID", "Invalid process PID").to_string());
    }
    let output = Command::new("/bin/ps")
        .args(["-p", &pid.to_string(), "-o", "ppid=,user=,etime=,command="])
        .output()
        .map_err(|e| match loc {
            Locale::ZhHans => format!("无法读取进程参数 (PID {}): {}", pid, e),
            Locale::En => format!("Failed to inspect process (PID {}): {}", pid, e),
        })?;

    if !output.status.success() {
        return Err(match loc {
            Locale::ZhHans => format!("进程已退出或无权限读取 (PID {})", pid),
            Locale::En => format!("Process exited or unavailable (PID {})", pid),
        });
    }

    let cwd = query_proc_cwd(pid)
        .map(|p| shorten_home(Path::new(&p)))
        .unwrap_or_default();
    let exe_path = if fallback_exe.trim().is_empty() {
        query_pid_live_identity_full(pid)
            .map(|(_, _, exe, _)| exe)
            .unwrap_or_default()
    } else {
        fallback_exe.trim().to_string()
    };

    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout
        .lines()
        .find_map(|line| parse_ps_inspect_line(pid, line, exe_path.clone(), cwd.clone()))
        .ok_or_else(|| match loc {
            Locale::ZhHans => format!("未获取到进程命令行详情 (PID {})", pid),
            Locale::En => format!("No process command line details found (PID {})", pid),
        })
}

fn sensitive_key(name: &str) -> bool {
    let key = name.trim_matches(['"', '\'', '-']);
    let tail = key.rsplit(['-', '.']).next().unwrap_or_default();
    matches!(
        tail,
        "password"
            | "passwd"
            | "passphrase"
            | "secret"
            | "token"
            | "authorization"
            | "cookie"
            | "apikey"
            | "clientsecret"
            | "accesstoken"
            | "refreshtoken"
    ) || key == "api-key"
        || key.ends_with("-api-key")
        || key.ends_with("-access-key-id")
        || key.ends_with("-secret-access-key")
}

/// ps 展示的命令行不保留可靠的参数边界，命中敏感字段时整行省略，避免泄露多词值。
fn contains_sensitive_arguments(command: &str) -> bool {
    let normalized = command.to_ascii_lowercase().replace('_', "-");
    let mut user_option = false;
    normalized.split_whitespace().any(|word| {
        let token = word.trim_matches(['"', '\'']);
        let user_value = user_option
            || token.starts_with("-u")
            || token.starts_with("--user=")
            || token.starts_with("--proxy-user=");
        if user_value && token.contains(':') {
            return true;
        }
        user_option = matches!(token, "-u" | "--user" | "--proxy-user");
        if let Some((_, url)) = word.split_once("://")
            && url
                .split(['/', '?', '#'])
                .next()
                .is_some_and(|host| host.contains('@'))
        {
            return true;
        }
        if token.starts_with('-') && sensitive_key(token) {
            return true;
        }
        let token = token.strip_prefix("-h").unwrap_or(token);
        // 支持环境变量赋值、嵌套标头和 URL 查询参数。
        token.split(['?', '&', ';', ',', '{']).any(|field| {
            field
                .rsplit_once(['=', ':'])
                .is_some_and(|(names, _)| names.split(['=', ':']).any(sensitive_key))
        })
    })
}

/// 生成中英双语进程检视详情 Markdown（用于一键复制排障信息）。
pub fn format_process_inspect_markdown(detail: &ProcessInspectDetail, loc: Locale) -> String {
    let exe_disp = if detail.exe_path.trim().is_empty() {
        "—".to_string()
    } else {
        sanitize_terminal_text(detail.exe_path.trim())
    };
    let cwd_disp = if detail.cwd.trim().is_empty() {
        pick_for(loc, "（根目录或不可读取）", "(root or unavailable)").to_string()
    } else {
        sanitize_terminal_text(detail.cwd.trim())
    };
    let user_disp = sanitize_terminal_text(detail.user.trim());
    let elapsed_disp = sanitize_terminal_text(detail.elapsed.trim());
    let command = sanitize_terminal_text(detail.command_line.trim());

    let mut out = String::with_capacity(512);
    let _ = writeln!(
        out,
        "{}",
        pick_for(loc, "### 进程深度检视", "### Process Inspector")
    );
    let _ = writeln!(out, "- PID: {} (PPID: {})", detail.pid, detail.ppid);
    let _ = writeln!(
        out,
        "- {}: {} · {}: {}",
        pick_for(loc, "用户", "User"),
        user_disp,
        pick_for(loc, "运行时长", "Elapsed"),
        elapsed_disp
    );
    let _ = writeln!(
        out,
        "- {}: `{}`",
        pick_for(loc, "可执行文件", "Executable"),
        exe_disp
    );
    let _ = writeln!(
        out,
        "- {}: `{}`",
        pick_for(loc, "工作目录 (CWD)", "Working Dir (CWD)"),
        cwd_disp
    );
    if contains_sensitive_arguments(&command) {
        out.push_str(pick_for(
            loc,
            "- 命令行已隐藏，可能包含敏感参数。\n",
            "- Command line omitted because it may contain sensitive arguments.\n",
        ));
    } else {
        let _ = writeln!(
            out,
            "- {}:\n```sh\n{}\n```",
            pick_for(loc, "完整命令行", "Command Line"),
            command.replace("```", "` ` `")
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proc_ffi::SystemMemorySnapshot;
    use crate::runtime::{AppFamilyUsage, ProcessMember};

    const MIB: u64 = 1024 * 1024;

    fn make_member(pid: u32, name: &str, exe_path: &str, footprint_bytes: u64) -> ProcessMember {
        ProcessMember {
            pid,
            ppid: 1,
            start_tvsec: 1_700_000_000,
            name: name.to_string(),
            exe_path: exe_path.to_string(),
            footprint_bytes,
            cpu_pct: 1.5,
            is_frozen: false,
            is_rosetta: false,
        }
    }

    fn make_family(
        key: &str,
        name: &str,
        bundle_id: Option<&str>,
        footprint_bytes: u64,
        members: Vec<ProcessMember>,
    ) -> AppFamilyUsage {
        AppFamilyUsage {
            family_key: key.to_string(),
            display_name: name.to_string(),
            app_id: None,
            bundle_id: bundle_id.map(str::to_string),
            app_path: Some(key.to_string()),
            icon_png_path: None,
            icon_text: "AP".to_string(),
            icon_color: 0x3b82f6,
            lead_pid: members.first().map(|m| m.pid).unwrap_or(0),
            total_footprint_bytes: footprint_bytes,
            total_cpu_pct: 5.0,
            process_count: members.len(),
            frozen_count: members.iter().filter(|m| m.is_frozen).count(),
            has_rosetta: false,
            is_protected: false,
            is_user_owned: true,
            members,
        }
    }

    #[test]
    fn select_heavy_freeze_candidates_filters_and_sorts_correctly() {
        let mut protected_fam = make_family(
            "/System/Library/CoreServices/Finder.app",
            "Finder",
            Some("com.apple.finder"),
            900 * MIB,
            vec![make_member(
                101,
                "Finder",
                "/System/Library/CoreServices/Finder.app/Contents/MacOS/Finder",
                900 * MIB,
            )],
        );
        protected_fam.is_protected = true;

        let mut frozen_fam = make_family(
            "/Applications/FrozenApp.app",
            "FrozenApp",
            Some("com.example.frozen"),
            850 * MIB,
            vec![make_member(
                102,
                "FrozenApp",
                "/Applications/FrozenApp.app/Contents/MacOS/FrozenApp",
                850 * MIB,
            )],
        );
        frozen_fam.frozen_count = 1;
        frozen_fam.members[0].is_frozen = true;

        let empty_fam = make_family(
            "/Applications/EmptyApp.app",
            "EmptyApp",
            Some("com.example.empty"),
            700 * MIB,
            Vec::new(),
        );

        let ime_fam = make_family(
            "/Library/Input Methods/MyIME.app",
            "MyIME",
            Some("com.example.ime"),
            650 * MIB,
            vec![make_member(
                103,
                "MyIME",
                "/Library/Input Methods/MyIME.app/Contents/MacOS/MyIME",
                650 * MIB,
            )],
        );

        let appcycle_fam = make_family(
            "/Applications/AppCycle.app",
            "AppCycle",
            Some("com.appcycle.desktop"),
            620 * MIB,
            vec![make_member(
                104,
                "AppCycle",
                "/Applications/AppCycle.app/Contents/MacOS/AppCycle",
                620 * MIB,
            )],
        );

        let sys_member_fam = make_family(
            "/Applications/WithSysProc.app",
            "WithSysProc",
            Some("com.example.sysproc"),
            610 * MIB,
            vec![make_member(
                105,
                "launchd",
                "/usr/libexec/some_daemon",
                610 * MIB,
            )],
        );

        let below_threshold = make_family(
            "/Applications/SmallApp.app",
            "SmallApp",
            Some("com.example.small"),
            299 * MIB,
            vec![make_member(
                106,
                "SmallApp",
                "/Applications/SmallApp.app/Contents/MacOS/SmallApp",
                299 * MIB,
            )],
        );

        let cand_a = make_family(
            "/Applications/Alpha.app",
            "Alpha",
            Some("com.example.alpha"),
            400 * MIB,
            vec![make_member(
                201,
                "Alpha",
                "/Applications/Alpha.app/Contents/MacOS/Alpha",
                400 * MIB,
            )],
        );
        let cand_b = make_family(
            "/Applications/Beta.app",
            "Beta",
            Some("com.example.beta"),
            1200 * MIB,
            vec![
                make_member(
                    202,
                    "Beta",
                    "/Applications/Beta.app/Contents/MacOS/Beta",
                    700 * MIB,
                ),
                make_member(
                    203,
                    "Beta Helper",
                    "/Applications/Beta.app/Contents/Frameworks/Beta Helper.app/Contents/MacOS/Beta Helper",
                    500 * MIB,
                ),
            ],
        );
        let cand_c = make_family(
            "/Applications/Gamma.app",
            "Gamma",
            Some("com.example.gamma"),
            600 * MIB,
            vec![make_member(
                204,
                "Gamma",
                "/Applications/Gamma.app/Contents/MacOS/Gamma",
                600 * MIB,
            )],
        );
        let cand_d = make_family(
            "/Applications/Delta.app",
            "Delta",
            Some("com.example.delta"),
            300 * MIB,
            vec![make_member(
                205,
                "Delta",
                "/Applications/Delta.app/Contents/MacOS/Delta",
                300 * MIB,
            )],
        );

        let snap = RuntimeSnapshot {
            memory: SystemMemorySnapshot::default(),
            families: vec![
                protected_fam,
                frozen_fam,
                empty_fam,
                ime_fam,
                appcycle_fam,
                sys_member_fam,
                below_threshold,
                cand_a,
                cand_b,
                cand_c,
                cand_d,
            ],
            orphans: Vec::new(),
            ports: Vec::new(),
            total_processes: 11,
            frozen_family_count: 1,
        };

        let plan = select_heavy_freeze_candidates(&snap, 300 * MIB, 3);
        assert_eq!(plan.candidates.len(), 3);
        assert_eq!(plan.candidates[0].display_name, "Beta");
        assert_eq!(plan.candidates[0].process_count, 2);
        assert_eq!(plan.candidates[1].display_name, "Gamma");
        assert_eq!(plan.candidates[2].display_name, "Alpha");
        assert_eq!(plan.total_footprint_bytes, (1200 + 600 + 400) * MIB);

        let zero_max = select_heavy_freeze_candidates(&snap, 300 * MIB, 0);
        assert!(zero_max.candidates.is_empty());
        assert_eq!(zero_max.total_footprint_bytes, 0);
    }

    #[test]
    fn parse_ps_inspect_line_parses_spaces_and_rejects_malformed_lines() {
        let line = "  502 jiabinfeng  02:14:33 /Applications/Visual Studio Code.app/Contents/MacOS/Electron --type=renderer --app-path='/Users/dev/my project' --flag\n";
        let detail = parse_ps_inspect_line(
            4242,
            line,
            "/Applications/Visual Studio Code.app/Contents/MacOS/Electron".to_string(),
            "~/code/my project".to_string(),
        )
        .expect("should parse valid ps output line");

        assert_eq!(detail.pid, 4242);
        assert_eq!(detail.ppid, 502);
        assert_eq!(detail.user, "jiabinfeng");
        assert_eq!(detail.elapsed, "02:14:33");
        assert_eq!(detail.cwd, "~/code/my project");
        assert_eq!(
            detail.command_line,
            "/Applications/Visual Studio Code.app/Contents/MacOS/Electron --type=renderer --app-path='/Users/dev/my project' --flag"
        );

        assert!(parse_ps_inspect_line(4242, "", "".into(), "".into()).is_none());
        assert!(parse_ps_inspect_line(4242, "   \n", "".into(), "".into()).is_none());
        assert!(
            parse_ps_inspect_line(4242, "PPID USER ELAPSED COMMAND", "".into(), "".into())
                .is_none()
        );
        assert!(
            parse_ps_inspect_line(4242, "502 jiabinfeng 00:10", "".into(), "".into()).is_none()
        );
        assert!(parse_ps_inspect_line(0, line, "".into(), "".into()).is_none());
    }

    #[test]
    fn format_process_inspect_markdown_supports_zh_and_en() {
        let detail = ProcessInspectDetail {
            pid: 9001,
            ppid: 1,
            user: "alice".to_string(),
            elapsed: "1-04:12:05".to_string(),
            exe_path: "/opt/homebrew/bin/node".to_string(),
            cwd: "~/workspace/appcycle".to_string(),
            command_line: "node --max-old-space-size=4096 server.js --port 3000".to_string(),
        };

        let zh = format_process_inspect_markdown(&detail, Locale::ZhHans);
        assert!(zh.contains("9001"));
        assert!(zh.contains("alice"));
        assert!(zh.contains("1-04:12:05"));
        assert!(zh.contains("~/workspace/appcycle"));
        assert!(zh.contains("node --max-old-space-size=4096 server.js --port 3000"));
        assert!(zh.contains("工作目录") || zh.contains("命令行"));

        let en = format_process_inspect_markdown(&detail, Locale::En);
        assert!(en.contains("9001"));
        assert!(en.contains("alice"));
        assert!(en.contains("1-04:12:05"));
        assert!(en.contains("~/workspace/appcycle"));
        assert!(en.contains("node --max-old-space-size=4096 server.js --port 3000"));
        assert!(en.contains("Working Dir") || en.contains("Command"));
    }

    #[test]
    fn shared_report_omits_sensitive_commands_without_changing_local_details() {
        for command in [
            "serve --TOKEN=example-value",
            "serve --password 'example-value with spaces'",
            "serve --api_key example-value",
            "env SERVICE_CLIENT_SECRET=example-value serve",
            "curl -H 'Authorization: Bearer example-value'",
            "curl -HAuthorization:Basic example-value",
            "curl -u demo:example-value",
            "curl --user=demo:example-value",
            "curl --proxy-user=demo:example-value",
            "curl --header=X-API-Key:example-value",
            "curl --cookie session=example-value",
            "sync https://user:example-value@example.invalid/path",
            "sync https://example.invalid/?q=one&access_token=example-value",
            "serve --pass\x1b[31mword=example-value",
        ] {
            let detail = ProcessInspectDetail {
                pid: 321,
                ppid: 123,
                user: "alice".into(),
                elapsed: "01:00".into(),
                exe_path: "/opt/demo".into(),
                cwd: "~/workspace".into(),
                command_line: command.into(),
            };
            for loc in [Locale::En, Locale::ZhHans] {
                let md = format_process_inspect_markdown(&detail, loc);
                assert!(md.contains("321") && md.contains("~/workspace"));
                assert!(!md.contains("example-value"));
                assert!(!md.contains("with spaces"));
                assert!(!md.contains("```sh"));
                assert!(md.contains(pick_for(loc, "已隐藏", "omitted")));
            }
            assert_eq!(detail.command_line, command);
        }
    }

    #[test]
    fn ordinary_debug_options_and_url_paths_remain_shareable() {
        let command = "node --tokenizer=model --token-count 16 https://example.invalid/@dev";
        let line = format!("123 alice 01:00 {command}");
        let detail = parse_ps_inspect_line(321, &line, "/opt/node".into(), String::new())
            .expect("process details");
        assert!(format_process_inspect_markdown(&detail, Locale::En).contains(command));
    }

    #[test]
    fn inspect_process_detail_reads_current_process_and_rejects_invalid_pid() {
        assert!(inspect_process_detail(0, "").is_err());
        let me = std::process::id();
        let detail = inspect_process_detail(me, "").expect("current process should be inspectable");
        assert_eq!(detail.pid, me);
        assert!(!detail.user.is_empty());
        assert!(!detail.elapsed.is_empty());
        assert!(!detail.command_line.is_empty());
    }
}
