use std::process::Command;

// 在更新任务线程等待，仅接受本次明确点击。应用名与失败原因均走 argv，不拼接脚本。
pub(super) fn continue_without_snapshot(name: &str, reason: &str) -> bool {
    const PROMPT: &str = r#"on run argv
        set appName to item 1 of argv
        set errReason to item 2 of argv
        set msg to appName & " 的快照创建失败。" & return & "原因：" & errReason & return & return & "继续后无法通过本次快照回滚。"
        set choice to display dialog msg with title "AppCycle" buttons {"取消", "继续更新"} default button "取消" cancel button "取消" with icon caution giving up after 120
        if not (gave up of choice) and (button returned of choice) is "继续更新" then return "confirmed"
    end run"#;
    let short_reason: String = reason
        .chars()
        .filter(|c| !c.is_control())
        .take(140)
        .collect();
    Command::new("/usr/bin/osascript")
        .args(["-e", PROMPT, "--", name, &short_reason])
        .output()
        .is_ok_and(|out| out.status.success() && out.stdout == b"confirmed\n")
}
