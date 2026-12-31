//! 运行监控内联进程检视器底部「打开文件与卷宗」按需透视子面板。

use std::cell::RefCell;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::fs_utils::shorten_home;
use appcycle_core::runtime::{
    OpenFileCategory, OpenFileEntry, ProcessOpenFilesSummary, format_open_files_markdown,
    inspect_process_open_files,
};
use appcycle_core::trash::reveal_in_finder;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::badge;

const OPEN_FILES_MAX_ENTRIES: usize = 40;

static OPEN_FILES_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Clone)]
enum OpenFilesLoad {
    Loading,
    Loaded(ProcessOpenFilesSummary),
    Error(String),
}

#[derive(Clone)]
struct OpenFilesState {
    pid: u32,
    seq: u64,
    load: OpenFilesLoad,
}

thread_local! {
    static OPEN_FILES_STATE: RefCell<Option<OpenFilesState>> = const { RefCell::new(None) };
}

pub(super) fn clear_open_files_state() {
    OPEN_FILES_STATE.with(|cell| {
        *cell.borrow_mut() = None;
    });
}

pub(super) fn derive_proc_name(exe_path: &str, command_line: &str, pid: u32) -> String {
    if let Some(name) = Path::new(exe_path.trim())
        .file_name()
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return name.to_string();
    }
    if let Some(first_tok) = command_line.split_whitespace().next()
        && let Some(name) = Path::new(first_tok)
            .file_name()
            .and_then(|s| s.to_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
    {
        return name.to_string();
    }
    format!("PID {}", pid)
}

fn can_reveal_open_file(entry: &OpenFileEntry) -> bool {
    entry.category != OpenFileCategory::SocketOrPipe && entry.path.starts_with('/')
}

fn format_display_path(raw: &str) -> String {
    if raw.starts_with('/') {
        shorten_home(Path::new(raw))
    } else {
        raw.to_string()
    }
}

fn category_badge_colors(cat: OpenFileCategory, p: Palette) -> (gpui::Rgba, gpui::Rgba) {
    match cat {
        OpenFileCategory::Volume => (p.warning_soft, p.warning),
        OpenFileCategory::UserFile => (p.accent_soft, p.accent_text),
        OpenFileCategory::CacheOrLog | OpenFileCategory::System => (p.track, p.text_subtle),
        OpenFileCategory::SocketOrPipe => (p.surface_elevated, p.text_muted),
    }
}

fn stat_labels(summary: &ProcessOpenFilesSummary, loc: Locale) -> (String, String, String, String) {
    match loc {
        Locale::ZhHans => (
            format!("总句柄 {}", summary.total_fds),
            format!("文件 {}", summary.regular_file_count),
            if summary.volume_lock_count > 0 {
                format!("⚠ 卷宗锁定 {}", summary.volume_lock_count)
            } else {
                "卷宗 0".to_string()
            },
            format!("Socket {}", summary.socket_or_pipe_count),
        ),
        Locale::En => (
            format!("{} FDs", summary.total_fds),
            format!("Files {}", summary.regular_file_count),
            if summary.volume_lock_count > 0 {
                format!("⚠ Volumes {}", summary.volume_lock_count)
            } else {
                "Volumes 0".to_string()
            },
            format!("Sockets {}", summary.socket_or_pipe_count),
        ),
    }
}

impl AppCycleView {
    pub(super) fn trigger_scan_open_files(&mut self, pid: u32, cx: &mut Context<Self>) {
        let seq = OPEN_FILES_SEQ.fetch_add(1, Ordering::Relaxed);
        OPEN_FILES_STATE.with(|cell| {
            *cell.borrow_mut() = Some(OpenFilesState {
                pid,
                seq,
                load: OpenFilesLoad::Loading,
            });
        });
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { inspect_process_open_files(pid, OPEN_FILES_MAX_ENTRIES) })
                .await;
            let _ = this.update(cx, |_, cx| {
                if !super::is_process_inspected(pid) {
                    return;
                }
                let updated = OPEN_FILES_STATE.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let Some(st) = guard.as_mut() else {
                        return false;
                    };
                    if st.pid != pid || st.seq != seq {
                        return false;
                    }
                    st.load = match res {
                        Ok(summary) => OpenFilesLoad::Loaded(summary),
                        Err(err) => OpenFilesLoad::Error(err),
                    };
                    true
                });
                if updated {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn render_open_files_section(
        &self,
        pid: u32,
        proc_name: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let pid_id = pid as usize;
        let state = OPEN_FILES_STATE.with(|cell| {
            cell.borrow()
                .as_ref()
                .filter(|st| st.pid == pid)
                .map(|st| st.load.clone())
        });

        let wrap = div()
            .mt(px(3.0))
            .pt(px(6.0))
            .border_t_1()
            .border_color(p.border)
            .flex()
            .flex_col()
            .gap(px(5.0));

        match state {
            None => wrap
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .min_w(px(0.0))
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text_muted)
                                        .child(pick_for(
                                            loc,
                                            "打开文件与卷宗",
                                            "Open Files & Volumes",
                                        )),
                                )
                                .child(div().text_size(px(10.0)).text_color(p.text_subtle).child(
                                    pick_for(
                                        loc,
                                        "按需探测外置磁盘锁定与文件句柄",
                                        "On-demand external volume locks & FDs",
                                    ),
                                )),
                        )
                        .child(
                            div()
                                .id(("rt-of-scan", pid_id))
                                .cursor_pointer()
                                .flex_shrink_0()
                                .px(px(7.0))
                                .py(px(2.5))
                                .rounded(px(4.0))
                                .bg(p.surface_elevated)
                                .border_1()
                                .border_color(p.border_strong)
                                .hover(|s| s.bg(p.surface_hover).border_color(p.accent))
                                .text_size(px(10.0))
                                .text_color(p.text_muted)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.trigger_scan_open_files(pid, cx);
                                }))
                                .child(pick_for(loc, "扫描打开文件", "Scan Open Files")),
                        ),
                )
                .into_any_element(),
            Some(OpenFilesLoad::Loading) => wrap
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(p.text_subtle)
                        .child(pick_for(
                            loc,
                            "正在扫描进程打开文件与外置卷宗锁定…",
                            "Scanning open files and volume locks…",
                        )),
                )
                .into_any_element(),
            Some(OpenFilesLoad::Error(err)) => wrap
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(div().text_size(px(10.5)).text_color(p.danger).child(err))
                        .child(
                            div()
                                .id(("rt-of-retry", pid_id))
                                .cursor_pointer()
                                .flex_shrink_0()
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(4.0))
                                .bg(p.surface_elevated)
                                .border_1()
                                .border_color(p.border)
                                .hover(|s| s.bg(p.surface_hover))
                                .text_size(px(10.0))
                                .text_color(p.text_muted)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.trigger_scan_open_files(pid, cx);
                                }))
                                .child(pick_for(loc, "重试", "Retry")),
                        ),
                )
                .into_any_element(),
            Some(OpenFilesLoad::Loaded(summary)) => {
                let (fds_lbl, files_lbl, vol_lbl, sock_lbl) = stat_labels(&summary, loc);
                let has_vol_locks = summary.volume_lock_count > 0;
                let summary_for_md = summary.clone();
                let proc_name_for_md = proc_name.clone();

                let header = div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .flex_wrap()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .flex_wrap()
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text_muted)
                                    .child(pick_for(loc, "打开文件与卷宗", "Open Files & Volumes")),
                            )
                            .child(badge(fds_lbl, p.track, p.text_muted))
                            .child(badge(files_lbl, p.track, p.text_muted))
                            .child(badge(
                                vol_lbl,
                                if has_vol_locks {
                                    p.warning_soft
                                } else {
                                    p.track
                                },
                                if has_vol_locks {
                                    p.warning
                                } else {
                                    p.text_subtle
                                },
                            ))
                            .child(badge(sock_lbl, p.surface_elevated, p.text_subtle)),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .id(("rt-of-refresh", pid_id))
                                    .cursor_pointer()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border)
                                    .hover(|s| s.bg(p.surface_hover))
                                    .text_size(px(10.0))
                                    .text_color(p.text_muted)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.trigger_scan_open_files(pid, cx);
                                    }))
                                    .child(pick_for(loc, "重新扫描", "Refresh")),
                            )
                            .child(
                                div()
                                    .id(("rt-of-copy-md", pid_id))
                                    .cursor_pointer()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border)
                                    .hover(|s| s.bg(p.surface_hover))
                                    .text_size(px(10.0))
                                    .text_color(p.text_muted)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let cur = current_locale();
                                        let md = format_open_files_markdown(
                                            &summary_for_md,
                                            &proc_name_for_md,
                                            cur,
                                        );
                                        match copy_text_to_clipboard(&md) {
                                            Ok(()) => this.set_toast(
                                                pick_for(
                                                    cur,
                                                    "已复制进程打开文件清单 (Markdown)",
                                                    "Copied open files list (Markdown)",
                                                ),
                                                cx,
                                            ),
                                            Err(e) => this.set_toast(e, cx),
                                        }
                                    }))
                                    .child(pick_for(loc, "复制句柄清单", "Copy FDs")),
                            ),
                    );

                let body: AnyElement = if summary.entries.is_empty() {
                    div()
                        .px(px(8.0))
                        .py(px(5.0))
                        .rounded(px(4.0))
                        .bg(p.bg)
                        .border_1()
                        .border_color(p.border)
                        .text_size(px(10.5))
                        .text_color(p.text_subtle)
                        .child(pick_for(
                            loc,
                            "未检测到可读打开文件或网络端点",
                            "No readable open files or network endpoints found",
                        ))
                        .into_any_element()
                } else {
                    div()
                        .id(("rt-of-scroll", pid_id))
                        .max_h(px(210.0))
                        .overflow_y_scroll()
                        .rounded(px(4.0))
                        .bg(p.bg)
                        .border_1()
                        .border_color(p.border)
                        .p(px(5.0))
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .children(summary.entries.iter().enumerate().map(|(idx, entry)| {
                            let (cat_bg, cat_fg) = category_badge_colors(entry.category, p);
                            let revealable = can_reveal_open_file(entry);
                            let reveal_path = entry.path.clone();
                            let disp_path = format_display_path(&entry.path);
                            let fd_label = if entry.file_type.is_empty() {
                                entry.fd.clone()
                            } else {
                                format!("{}:{}", entry.fd, entry.file_type)
                            };
                            let rev_id = SharedString::from(format!(
                                "rt-of-rev-{}-{}-{}",
                                pid, idx, entry.fd
                            ));

                            div()
                                .px(px(6.0))
                                .py(px(3.0))
                                .rounded(px(4.0))
                                .hover(|s| s.bg(p.surface_hover))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .overflow_hidden()
                                        .child(badge(entry.category.label_for(loc), cat_bg, cat_fg))
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .font_family("Menlo")
                                                .text_size(px(10.0))
                                                .text_color(p.text_subtle)
                                                .child(fd_label),
                                        )
                                        .child(
                                            div()
                                                .min_w(px(0.0))
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .font_family("Menlo")
                                                .text_size(px(10.5))
                                                .text_color(
                                                    if entry.category == OpenFileCategory::Volume {
                                                        p.warning
                                                    } else {
                                                        p.text_muted
                                                    },
                                                )
                                                .child(disp_path),
                                        ),
                                )
                                .when(revealable, |d| {
                                    d.child(
                                        div()
                                            .id(rev_id)
                                            .cursor_pointer()
                                            .flex_shrink_0()
                                            .px(px(5.0))
                                            .py(px(1.5))
                                            .rounded(px(4.0))
                                            .bg(p.surface_elevated)
                                            .border_1()
                                            .border_color(p.border)
                                            .hover(|s| s.bg(p.surface_hover))
                                            .text_size(px(10.0))
                                            .text_color(p.text_muted)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if let Err(err) = reveal_in_finder(&reveal_path) {
                                                    this.set_toast(err, cx);
                                                }
                                            }))
                                            .child(pick_for(loc, "定位", "Reveal")),
                                    )
                                })
                        }))
                        .into_any_element()
                };

                wrap.child(header)
                    .child(body)
                    .when(summary.truncated, |d| {
                        d.child(div().text_size(px(10.0)).text_color(p.text_subtle).child(
                            match loc {
                                Locale::ZhHans => format!(
                                    "已按排障优先级截断展示前 {} 条（共 {} 个句柄）",
                                    summary.entries.len(),
                                    summary.total_fds
                                ),
                                Locale::En => format!(
                                    "Showing top {} prioritized entries (of {} total FDs)",
                                    summary.entries.len(),
                                    summary.total_fds
                                ),
                            },
                        ))
                    })
                    .into_any_element()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_files_thread_local_resets_cleanly() {
        clear_open_files_state();
        OPEN_FILES_STATE.with(|cell| {
            *cell.borrow_mut() = Some(OpenFilesState {
                pid: 123,
                seq: 1,
                load: OpenFilesLoad::Loading,
            });
        });
        assert!(OPEN_FILES_STATE.with(|cell| cell.borrow().is_some()));
        clear_open_files_state();
        assert!(OPEN_FILES_STATE.with(|cell| cell.borrow().is_none()));
    }

    #[test]
    fn derive_proc_name_and_reveal_eligibility_work() {
        assert_eq!(
            derive_proc_name("/Applications/Foo.app/Contents/MacOS/Foo", "", 10),
            "Foo"
        );
        assert_eq!(
            derive_proc_name("", "/usr/bin/python3 -m http.server", 10),
            "python3"
        );
        assert_eq!(derive_proc_name("", "", 10), "PID 10");

        let vol_entry = OpenFileEntry {
            fd: "5".to_string(),
            file_type: "REG".to_string(),
            path: "/Volumes/Disk/db.sqlite".to_string(),
            category: OpenFileCategory::Volume,
        };
        let sock_entry = OpenFileEntry {
            fd: "6".to_string(),
            file_type: "IPv4".to_string(),
            path: "127.0.0.1:8080".to_string(),
            category: OpenFileCategory::SocketOrPipe,
        };
        assert!(can_reveal_open_file(&vol_entry));
        assert!(!can_reveal_open_file(&sock_entry));
    }

    #[test]
    fn stat_labels_highlight_volume_locks_in_both_locales() {
        let sum = ProcessOpenFilesSummary {
            pid: 88,
            total_fds: 25,
            regular_file_count: 10,
            volume_lock_count: 2,
            socket_or_pipe_count: 4,
            entries: Vec::new(),
            truncated: false,
        };
        let (fds_zh, files_zh, vol_zh, sock_zh) = stat_labels(&sum, Locale::ZhHans);
        assert_eq!(fds_zh, "总句柄 25");
        assert_eq!(files_zh, "文件 10");
        assert_eq!(vol_zh, "⚠ 卷宗锁定 2");
        assert_eq!(sock_zh, "Socket 4");

        let (fds_en, files_en, vol_en, sock_en) = stat_labels(&sum, Locale::En);
        assert_eq!(fds_en, "25 FDs");
        assert_eq!(files_en, "Files 10");
        assert_eq!(vol_en, "⚠ Volumes 2");
        assert_eq!(sock_en, "Sockets 4");
    }
}
