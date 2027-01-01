use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use appcycle_core::HistoryKind;
use appcycle_core::discover::queue::{
    DiscoverQueueEntry, build_discover_brewfile, entry_to_discover_item, queue_entry_from_item,
    queue_key_for_item, summarize_discover_queue,
};
use appcycle_core::discover::{DiscoverItem, install_discover_item};
use appcycle_core::process::copy_to_clipboard;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for, updates as i18n};
use crate::ui::{card, progress_bar};

pub(crate) fn toggle_queue_entry(
    entries: &mut Vec<DiscoverQueueEntry>,
    item: &DiscoverItem,
) -> bool {
    let key = queue_key_for_item(item);
    if entries.iter().any(|e| e.key == key) {
        entries.retain(|e| e.key != key);
        return true;
    }
    let Some(entry) = queue_entry_from_item(item) else {
        return false;
    };
    entries.push(entry);
    true
}

pub(crate) fn format_queue_names_preview(entries: &[DiscoverQueueEntry]) -> String {
    let names: Vec<&str> = entries.iter().take(3).map(|e| e.name.as_str()).collect();
    let head = names.join(", ");
    let extra = entries.len().saturating_sub(3);
    if extra > 0 {
        format!("{head} +{extra}")
    } else {
        head
    }
}

pub(crate) fn format_queue_summary_label(
    loc: Locale,
    total: usize,
    cask_count: usize,
    formula_count: usize,
) -> String {
    match loc {
        Locale::ZhHans => {
            format!("已选 {total} 项（Cask {cask_count} · Formula {formula_count}）")
        }
        Locale::En => {
            format!("{total} selected ({cask_count} Cask · {formula_count} Formula)")
        }
    }
}

pub(crate) fn format_batch_install_result_toast(
    loc: Locale,
    stopped: bool,
    ok_count: usize,
    fail_count: usize,
    skipped_count: usize,
    first_error: Option<&str>,
) -> String {
    let base = match loc {
        Locale::ZhHans => {
            let prefix = if stopped {
                "装机队列已停止"
            } else {
                "批量安装完成"
            };
            format!("{prefix}：成功 {ok_count} · 失败 {fail_count} · 跳过 {skipped_count}")
        }
        Locale::En => {
            let prefix = if stopped {
                "Install queue stopped"
            } else {
                "Batch install finished"
            };
            format!(
                "{prefix}: {ok_count} succeeded · {fail_count} failed · {skipped_count} skipped"
            )
        }
    };
    if let Some(err) = first_error
        && fail_count > 0
    {
        format!("{base}（{err}）")
    } else {
        base
    }
}

impl AppCycleView {
    pub(crate) fn toggle_discover_queue_item(
        &mut self,
        item: &DiscoverItem,
        cx: &mut Context<Self>,
    ) {
        if self.roadmap.discover_queue.running {
            self.set_toast(
                pick_for(
                    current_locale(),
                    "批量安装进行中，请先停止队列后再修改清单",
                    "Batch install in progress — stop the queue before editing",
                ),
                cx,
            );
            return;
        }
        if toggle_queue_entry(&mut self.roadmap.discover_queue.entries, item) {
            cx.notify();
        }
    }

    pub(crate) fn clear_discover_queue(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.discover_queue.running {
            return;
        }
        self.roadmap.discover_queue.entries.clear();
        cx.notify();
    }

    pub(crate) fn copy_discover_queue_brewfile(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let brewfile = build_discover_brewfile(&self.roadmap.discover_queue.entries);
        if brewfile.is_empty() {
            self.set_toast(
                pick_for(
                    loc,
                    "装机清单为空，暂无可复制的 Brewfile",
                    "Install queue is empty — nothing to copy",
                ),
                cx,
            );
            return;
        }
        let count = brewfile.lines().count();
        match copy_to_clipboard(&brewfile) {
            Ok(()) => {
                let msg = match loc {
                    Locale::ZhHans => format!("已复制 Brewfile（共 {count} 项）到剪贴板"),
                    Locale::En => format!("Copied Brewfile ({count} items) to clipboard"),
                };
                self.set_toast(msg, cx);
            }
            Err(err) => {
                self.set_toast(i18n::toast_action_failed(loc, &err), cx);
            }
        }
    }

    pub(crate) fn cancel_batch_discover_install(&mut self, cx: &mut Context<Self>) {
        if let Some(flag) = &self.roadmap.discover_queue.cancel_flag {
            flag.store(true, Ordering::Relaxed);
            self.set_toast(
                pick_for(
                    current_locale(),
                    "正在当前项完成后停止装机队列…",
                    "Stopping queue after current item…",
                ),
                cx,
            );
        }
    }

    pub(crate) fn start_batch_discover_install(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.discover_queue.running || self.roadmap.discover_queue.entries.is_empty() {
            return;
        }
        // 单项安装尚未结束时，不允许批量任务再次调度同一目标。
        if self
            .roadmap
            .discover_queue
            .entries
            .iter()
            .any(|entry| self.discover_installing.contains(&entry.key))
        {
            self.set_toast(
                pick_for(
                    current_locale(),
                    "请等待当前安装完成",
                    "Wait for the current install to finish.",
                ),
                cx,
            );
            return;
        }
        let summary = summarize_discover_queue(&self.roadmap.discover_queue.entries);
        if !self.is_brew_installed() && summary.formula_count > 0 {
            self.copy_homebrew_install_cmd(true, cx);
            return;
        }

        let loc = current_locale();
        let queue = self.roadmap.discover_queue.entries.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.roadmap.discover_queue.running = true;
        self.roadmap.discover_queue.cancel_flag = Some(cancel.clone());
        self.roadmap.discover_queue.progress = Some((
            0,
            queue.len(),
            pick_for(loc, "准备开始批量安装…", "Preparing batch install…").into(),
        ));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let total = queue.len();
            let mut ok_count = 0usize;
            let mut fail_count = 0usize;
            let mut first_error: Option<String> = None;

            for (pos, entry) in queue.into_iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let entry_key = entry.key.clone();
                let entry_name = entry.name.clone();
                let _ = this.update(cx, |view, cx| {
                    view.roadmap.discover_queue.progress =
                        Some((pos + 1, total, entry_name.clone()));
                    view.discover_installing.insert(entry_key.clone());
                    cx.notify();
                });

                let entry_run = entry.clone();
                let res = cx
                    .background_executor()
                    .spawn(async move {
                        let item = entry_to_discover_item(&entry_run);
                        install_discover_item(&item)
                    })
                    .await;

                let _ = this.update(cx, |view, cx| {
                    let loc = current_locale();
                    view.discover_installing.remove(&entry_key);
                    match res {
                        Ok(msg) => {
                            ok_count += 1;
                            view.finish_discover_install(&entry_key);
                            view.push_history(
                                HistoryKind::Install,
                                i18n::history_fetch_title(loc, &entry_name),
                                msg,
                                None,
                            );
                            cx.notify();
                        }
                        Err(err) => {
                            fail_count += 1;
                            if first_error.is_none() {
                                first_error = Some(format!("{entry_name}: {err}"));
                            }
                        }
                    }
                });
            }

            let stopped = cancel.load(Ordering::Relaxed);
            let skipped_count = total.saturating_sub(ok_count + fail_count);
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.roadmap.discover_queue.running = false;
                view.roadmap.discover_queue.cancel_flag = None;
                view.roadmap.discover_queue.progress = None;
                let toast = format_batch_install_result_toast(
                    loc,
                    stopped,
                    ok_count,
                    fail_count,
                    skipped_count,
                    first_error.as_deref(),
                );
                view.set_toast(toast, cx);
                if ok_count > 0 {
                    view.trigger_scan(cx);
                }
            });
        })
        .detach();
    }

    pub(crate) fn render_discover_queue_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let st = &self.roadmap.discover_queue;
        if st.entries.is_empty() && !st.running {
            return None;
        }
        let p = self.p();
        let loc = current_locale();

        let content = if st.running {
            let (cur, total, name) =
                st.progress
                    .clone()
                    .unwrap_or((0, st.entries.len(), String::new()));
            let ratio = if total == 0 {
                0.0
            } else {
                cur as f32 / total as f32
            };
            let status_text = match loc {
                Locale::ZhHans => format!("正在安装 {cur}/{total} · {name}"),
                Locale::En => format!("Installing {cur}/{total} · {name}"),
            };
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text)
                                .truncate()
                                .child(status_text),
                        )
                        .child(progress_bar(ratio, p.accent, p, 6.0)),
                )
                .child(
                    div()
                        .id("discover-q-stop")
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .cursor_pointer()
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(px(8.0))
                        .bg(p.danger_soft)
                        .border_1()
                        .border_color(p.danger)
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.danger)
                        .hover(|s| s.opacity(0.9))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.cancel_batch_discover_install(cx);
                        }))
                        .child(pick_for(loc, "停止队列", "Stop")),
                )
                .into_any_element()
        } else {
            let summary = summarize_discover_queue(&st.entries);
            let title = format_queue_summary_label(
                loc,
                summary.total,
                summary.cask_count,
                summary.formula_count,
            );
            let names_preview = format_queue_names_preview(&st.entries);
            let install_btn_label = match loc {
                Locale::ZhHans => format!("批量安装 ({})", summary.total),
                Locale::En => format!("Install ({})", summary.total),
            };

            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .truncate()
                                .child(title),
                        )
                        .when(!names_preview.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .truncate()
                                    .child(names_preview),
                            )
                        }),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("discover-q-clear")
                                .flex_shrink_0()
                                .whitespace_nowrap()
                                .cursor_pointer()
                                .px(px(10.0))
                                .py(px(6.0))
                                .rounded(px(8.0))
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border)
                                .text_size(px(11.0))
                                .text_color(p.text_muted)
                                .hover(|s| s.border_color(p.border_strong).text_color(p.text))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.clear_discover_queue(cx);
                                }))
                                .child(pick_for(loc, "清空", "Clear")),
                        )
                        .child(
                            div()
                                .id("discover-q-copy-brewfile")
                                .flex_shrink_0()
                                .whitespace_nowrap()
                                .cursor_pointer()
                                .px(px(11.0))
                                .py(px(6.0))
                                .rounded(px(8.0))
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border_strong)
                                .text_size(px(11.0))
                                .text_color(p.text)
                                .hover(|s| s.border_color(p.accent).text_color(p.accent_text))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.copy_discover_queue_brewfile(cx);
                                }))
                                .child(pick_for(loc, "复制 Brewfile", "Copy Brewfile")),
                        )
                        .child(
                            div()
                                .id("discover-q-install")
                                .flex_shrink_0()
                                .whitespace_nowrap()
                                .cursor_pointer()
                                .px(px(12.0))
                                .py(px(6.0))
                                .rounded(px(8.0))
                                .bg(p.accent)
                                .border_1()
                                .border_color(p.accent)
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(0xffffff))
                                .hover(|s| s.opacity(0.9))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.start_batch_discover_install(cx);
                                }))
                                .child(install_btn_label),
                        ),
                )
                .into_any_element()
        };

        Some(
            card(p)
                .bg(p.surface_elevated)
                .border_color(p.border_strong)
                .px(px(14.0))
                .py(px(10.0))
                .child(content)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use appcycle_core::discover::{DiscoverItem, DiscoverSource};

    use super::*;

    fn sample_item(source: DiscoverSource, id: &str, name: &str) -> DiscoverItem {
        DiscoverItem {
            id: id.into(),
            source,
            name: name.into(),
            desc: String::new(),
            version: "1.0".into(),
            badge: None,
            stars: None,
            homepage: None,
            download_url: None,
            installed: false,
        }
    }

    #[test]
    fn toggle_queue_entry_preserves_order_and_deduplicates() {
        let mut entries = Vec::new();
        let a = sample_item(DiscoverSource::Cask, "ghostty", "Ghostty");
        let b = sample_item(DiscoverSource::Formula, "ripgrep", "ripgrep");
        let gh = sample_item(DiscoverSource::GitHub, "owner/repo", "Repo");

        assert!(toggle_queue_entry(&mut entries, &a));
        assert!(toggle_queue_entry(&mut entries, &b));
        assert!(!toggle_queue_entry(&mut entries, &gh));
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].id, "ghostty");
        assert_eq!(entries[1].id, "ripgrep");

        // 再次点击移除 Ghostty
        assert!(toggle_queue_entry(&mut entries, &a));
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].id, "ripgrep");
    }

    #[test]
    fn toggling_an_alias_removes_the_same_cask_and_keeps_the_formula() {
        let mut entries = Vec::new();
        let cask = sample_item(DiscoverSource::Cask, "demo", "Demo");
        let mut alias = sample_item(DiscoverSource::Custom, "my-demo", "My Demo");
        alias.badge = Some("cask: demo".into());
        let formula = sample_item(DiscoverSource::Formula, "demo", "Demo CLI");
        assert!(toggle_queue_entry(&mut entries, &alias));
        assert!(toggle_queue_entry(&mut entries, &formula));
        assert!(toggle_queue_entry(&mut entries, &cask));
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].source, DiscoverSource::Formula);
        assert!(toggle_queue_entry(&mut entries, &cask));
        assert!(toggle_queue_entry(&mut entries, &alias));
        assert_eq!(entries.len(), 1);
    }

    #[test]
    fn preview_truncates_after_three_items() {
        let mut entries = Vec::new();
        for (id, name) in [
            ("ghostty", "Ghostty"),
            ("raycast", "Raycast"),
            ("zed", "Zed"),
            ("iina", "IINA"),
            ("keka", "Keka"),
        ] {
            toggle_queue_entry(&mut entries, &sample_item(DiscoverSource::Cask, id, name));
        }
        assert_eq!(
            format_queue_names_preview(&entries),
            "Ghostty, Raycast, Zed +2"
        );
        assert_eq!(
            format_queue_names_preview(&entries[..2]),
            "Ghostty, Raycast"
        );
    }

    #[test]
    fn summary_and_result_toast_are_localized() {
        assert_eq!(
            format_queue_summary_label(Locale::ZhHans, 3, 2, 1),
            "已选 3 项（Cask 2 · Formula 1）"
        );
        assert_eq!(
            format_queue_summary_label(Locale::En, 3, 2, 1),
            "3 selected (2 Cask · 1 Formula)"
        );
        assert_eq!(
            format_batch_install_result_toast(Locale::En, true, 1, 1, 2, Some("raycast: timeout")),
            "Install queue stopped: 1 succeeded · 1 failed · 2 skipped（raycast: timeout）"
        );
    }
}
