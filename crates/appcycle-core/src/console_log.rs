use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

use crate::fs_utils::now_timestamp_label;

const MAX_LOG_ENTRIES: usize = 400;
const MAX_CONSOLE_LINE_CHARS: usize = 2048;

/// 过滤终端 OSC / ANSI 控制序列及不可见控制字符，并限制单行长度防止 UI 渲染卡顿。
fn sanitize_console_line(raw: &str) -> String {
    let mut no_osc = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&']') {
            // 跳过 OSC 序列：\x1b] ... (\x07 | \x1b\\)
            chars.next();
            while let Some(oc) = chars.next() {
                if oc == '\x07' {
                    break;
                }
                if oc == '\x1b' && chars.peek() == Some(&'\\') {
                    chars.next();
                    break;
                }
            }
            continue;
        }
        no_osc.push(c);
    }
    let stripped = crate::homebrew::strip_ansi(&no_osc);
    let mut clean: String = stripped
        .chars()
        .filter(|c| !c.is_control() || *c == '\t')
        .take(MAX_CONSOLE_LINE_CHARS)
        .collect();
    let trimmed = clean.trim();
    if trimmed.len() != clean.len() {
        clean = trimmed.to_string();
    }
    clean
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsoleLogEntry {
    pub seq: u64,
    pub timestamp: String,
    pub tag: String,
    pub line: String,
    pub is_error: bool,
}

struct ConsoleLogStore {
    next_seq: u64,
    entries: VecDeque<ConsoleLogEntry>,
}

fn store() -> &'static Mutex<ConsoleLogStore> {
    static STORE: OnceLock<Mutex<ConsoleLogStore>> = OnceLock::new();
    STORE.get_or_init(|| {
        Mutex::new(ConsoleLogStore {
            next_seq: 1,
            entries: VecDeque::with_capacity(MAX_LOG_ENTRIES),
        })
    })
}

pub fn append_console_log(tag: &str, line: &str, is_error: bool) {
    let cleaned = sanitize_console_line(line);
    if cleaned.is_empty() {
        return;
    }
    let Ok(mut guard) = store().lock() else {
        return;
    };
    let seq = guard.next_seq;
    guard.next_seq = guard.next_seq.wrapping_add(1);
    if guard.entries.len() >= MAX_LOG_ENTRIES {
        guard.entries.pop_front();
    }
    guard.entries.push_back(ConsoleLogEntry {
        seq,
        timestamp: now_timestamp_label(),
        tag: tag.to_string(),
        line: cleaned,
        is_error,
    });
}

pub fn append_console_block(tag: &str, text: &str, is_error: bool) {
    for line in text.lines() {
        append_console_log(tag, line, is_error);
    }
}

pub fn snapshot_console_logs() -> Vec<ConsoleLogEntry> {
    store()
        .lock()
        .map(|g| g.entries.iter().cloned().collect())
        .unwrap_or_default()
}

pub fn console_log_count() -> usize {
    store().lock().map(|g| g.entries.len()).unwrap_or(0)
}

pub fn clear_console_logs() {
    if let Ok(mut guard) = store().lock() {
        guard.entries.clear();
    }
}

pub fn format_console_logs_plain() -> String {
    snapshot_console_logs()
        .into_iter()
        .map(|e| format!("[{}] [{}] {}", e.timestamp, e.tag, e.line))
        .collect::<Vec<_>>()
        .join("\n")
}

/// 将文本写入 macOS 系统剪贴板（复用 `process::copy_to_clipboard`）。
pub fn copy_text_to_clipboard(text: &str) -> Result<(), String> {
    crate::process::copy_to_clipboard(text)
}
