use std::cell::RefCell;

use appcycle_core::fs_utils::shorten_home;
use appcycle_core::i18n::{Locale, current_locale, pick_for};
use appcycle_core::process::copy_to_clipboard;
use appcycle_core::toolchain::{
    ToolchainPackageEntry, export_toolchain_inventory_json_to_downloads,
    filter_toolchain_package_entries, format_toolchain_packages_markdown,
    inspect_toolchain_packages,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::updates as i18n;
use crate::ui::badge;

#[derive(Default)]
struct ToolchainDrawerState {
    expanded: bool,
    loading: bool,
    loaded: bool,
    entries: Vec<ToolchainPackageEntry>,
    selected_eco: Option<String>,
    only_updatable: bool,
    seq: u64,
}

thread_local! {
    static DRAWER_STATE: RefCell<ToolchainDrawerState> = RefCell::new(ToolchainDrawerState::default());
}

pub(super) struct DrawerSnapshot {
    pub(super) expanded: bool,
    pub(super) loading: bool,
    pub(super) loaded: bool,
    pub(super) entries: Vec<ToolchainPackageEntry>,
    pub(super) selected_eco: Option<String>,
    pub(super) only_updatable: bool,
}

pub(super) fn drawer_snapshot() -> DrawerSnapshot {
    DRAWER_STATE.with(|s| {
        let st = s.borrow();
        DrawerSnapshot {
            expanded: st.expanded,
            loading: st.loading,
            loaded: st.loaded,
            entries: st.entries.clone(),
            selected_eco: st.selected_eco.clone(),
            only_updatable: st.only_updatable,
        }
    })
}

pub(super) fn toggle_drawer_expanded() -> (bool, bool) {
    DRAWER_STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.expanded = !st.expanded;
        let need_load = st.expanded && !st.loaded && !st.loading;
        (st.expanded, need_load)
    })
}

pub(super) fn select_or_toggle_eco(eco: &str) -> bool {
    DRAWER_STATE.with(|s| {
        let mut st = s.borrow_mut();
        let same_active = st.expanded
            && st
                .selected_eco
                .as_deref()
                .is_some_and(|cur| cur.eq_ignore_ascii_case(eco));
        if same_active {
            st.selected_eco = None;
        } else {
            st.expanded = true;
            st.selected_eco = Some(eco.to_string());
        }
        st.expanded && !st.loaded && !st.loading
    })
}

pub(super) fn clear_selected_eco() {
    DRAWER_STATE.with(|s| {
        s.borrow_mut().selected_eco = None;
    });
}

pub(super) fn toggle_only_updatable() {
    DRAWER_STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.only_updatable = !st.only_updatable;
    });
}

fn begin_load(force: bool) -> Option<u64> {
    DRAWER_STATE.with(|s| {
        let mut st = s.borrow_mut();
        if st.loading || (!force && st.loaded) {
            return None;
        }
        st.seq = st.seq.saturating_add(1);
        st.loading = true;
        Some(st.seq)
    })
}

fn apply_loaded_entries(req_seq: u64, entries: Vec<ToolchainPackageEntry>) -> bool {
    DRAWER_STATE.with(|s| {
        let mut st = s.borrow_mut();
        if st.seq != req_seq {
            return false;
        }
        st.entries = entries;
        st.loaded = true;
        st.loading = false;
        true
    })
}

fn format_ver_label(ver: &str) -> String {
    let trimmed = ver.trim();
    if trimmed.is_empty() {
        "-".to_string()
    } else if trimmed.starts_with('v') {
        trimmed.to_string()
    } else {
        format!("v{trimmed}")
    }
}

fn filtered_entries_from_snapshot(snap: &DrawerSnapshot) -> Vec<ToolchainPackageEntry> {
    filter_toolchain_package_entries(
        &snap.entries,
        snap.selected_eco.as_deref(),
        snap.only_updatable,
    )
    .into_iter()
    .cloned()
    .collect()
}

impl AppCycleView {
    pub(super) fn trigger_load_toolchain_packages(&mut self, force: bool, cx: &mut Context<Self>) {
        let Some(req_seq) = begin_load(force) else {
            return;
        };
        let updates_snapshot = self.updates.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let entries = cx
                .background_executor()
                .spawn(async move { inspect_toolchain_packages(&updates_snapshot) })
                .await;
            let _ = this.update(cx, |_, cx| {
                apply_loaded_entries(req_seq, entries);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn toggle_toolchain_drawer_action(&mut self, cx: &mut Context<Self>) {
        let (_, need_load) = toggle_drawer_expanded();
        if need_load {
            self.trigger_load_toolchain_packages(false, cx);
        } else {
            cx.notify();
        }
    }

    pub(super) fn toggle_toolchain_eco_pill(&mut self, eco: String, cx: &mut Context<Self>) {
        let need_load = select_or_toggle_eco(&eco);
        if need_load {
            self.trigger_load_toolchain_packages(false, cx);
        } else {
            cx.notify();
        }
    }

    pub(super) fn copy_toolchain_inventory_markdown_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let snap = drawer_snapshot();
        if snap.loading && !snap.loaded {
            self.set_toast(
                pick_for(
                    loc,
                    "正在盘点开发工具链，请稍候…",
                    "Inspecting toolchains, please wait…",
                ),
                cx,
            );
            return;
        }
        let filtered = filtered_entries_from_snapshot(&snap);
        let md = format_toolchain_packages_markdown(&filtered, snap.selected_eco.as_deref(), loc);
        match copy_to_clipboard(&md) {
            Ok(()) => {
                let count = filtered.len();
                let msg = match loc {
                    Locale::ZhHans => {
                        format!("已复制 {count} 项工具链盘点报告 (Markdown) 到剪贴板")
                    }
                    Locale::En => {
                        format!(
                            "Copied {count}-package toolchain inventory (Markdown) to clipboard"
                        )
                    }
                };
                self.set_toast(msg, cx);
            }
            Err(e) => self.set_toast(i18n::toast_action_failed(loc, &e), cx),
        }
    }

    pub(super) fn export_toolchain_inventory_json_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let snap = drawer_snapshot();
        if snap.loading && !snap.loaded {
            self.set_toast(
                pick_for(
                    loc,
                    "正在盘点开发工具链，请稍候…",
                    "Inspecting toolchains, please wait…",
                ),
                cx,
            );
            return;
        }
        let filtered = filtered_entries_from_snapshot(&snap);
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { export_toolchain_inventory_json_to_downloads(&filtered) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let cur_loc = current_locale();
                match res {
                    Ok(path) => {
                        let short = shorten_home(&path);
                        let msg = match cur_loc {
                            Locale::ZhHans => format!("已导出工具链盘点 JSON：{short}"),
                            Locale::En => format!("Exported toolchain inventory JSON: {short}"),
                        };
                        view.set_toast(msg, cx);
                    }
                    Err(e) => view.set_toast(i18n::toast_action_failed(cur_loc, &e), cx),
                }
            });
        })
        .detach();
    }

    pub(super) fn render_toolchain_inventory_drawer(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let loc = current_locale();
        let snap = drawer_snapshot();
        let filtered = filter_toolchain_package_entries(
            &snap.entries,
            snap.selected_eco.as_deref(),
            snap.only_updatable,
        );
        let updatable_total = snap
            .entries
            .iter()
            .filter(|e| e.target_version.is_some())
            .count();

        let summary_text = match loc {
            Locale::ZhHans => format!(
                "已筛选 {} / {} 个工具包",
                filtered.len(),
                snap.entries.len()
            ),
            Locale::En => format!(
                "Showing {} of {} packages",
                filtered.len(),
                snap.entries.len()
            ),
        };

        let toolbar = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .flex_wrap()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .flex_wrap()
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.text_muted)
                            .child(summary_text),
                    )
                    .when(updatable_total > 0, |d| {
                        let label = match loc {
                            Locale::ZhHans => format!("{updatable_total} 项可更新"),
                            Locale::En => format!("{updatable_total} updatable"),
                        };
                        d.child(badge(label, p.accent_soft, p.accent_text))
                    })
                    .when_some(snap.selected_eco.clone(), |d, eco| {
                        d.child(badge(eco, p.accent_soft, p.accent_text)).child(
                            div()
                                .id("tc-drawer-eco-all")
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(2.5))
                                .rounded(px(999.0))
                                .bg(p.surface_elevated)
                                .border_1()
                                .border_color(p.border)
                                .text_size(px(11.0))
                                .text_color(p.text_muted)
                                .hover(|s| s.bg(p.surface_hover))
                                .on_click(cx.listener(|_, _, _, cx| {
                                    clear_selected_eco();
                                    cx.notify();
                                }))
                                .child(pick_for(loc, "全部", "All")),
                        )
                    }),
            )
            .child(
                div()
                    .id("tc-drawer-only-updatable")
                    .cursor_pointer()
                    .px(px(9.0))
                    .py(px(4.0))
                    .rounded(px(999.0))
                    .bg(if snap.only_updatable {
                        p.accent_soft
                    } else {
                        p.surface_elevated
                    })
                    .border_1()
                    .border_color(if snap.only_updatable {
                        p.accent
                    } else {
                        p.border
                    })
                    .text_size(px(11.0))
                    .font_weight(if snap.only_updatable {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if snap.only_updatable {
                        p.accent_text
                    } else {
                        p.text_muted
                    })
                    .hover(|s| {
                        if snap.only_updatable {
                            s
                        } else {
                            s.bg(p.surface_hover)
                        }
                    })
                    .on_click(cx.listener(|_, _, _, cx| {
                        toggle_only_updatable();
                        cx.notify();
                    }))
                    .child(pick_for(loc, "仅看待更新", "Updatable Only")),
            );

        let body: AnyElement = if snap.loading && !snap.loaded {
            div()
                .py(px(18.0))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.0))
                .text_color(p.text_subtle)
                .child(pick_for(
                    loc,
                    "正在读取本机开发工具链清单…",
                    "Scanning local developer toolchains…",
                ))
                .into_any_element()
        } else if filtered.is_empty() {
            let empty_msg = if snap.entries.is_empty() {
                pick_for(
                    loc,
                    "暂未探测到受支持的全局开发工具包",
                    "No supported global toolchain packages detected",
                )
            } else if snap.only_updatable {
                pick_for(
                    loc,
                    "当前筛选条件下暂无待更新的工具包",
                    "No updatable packages match the current filter",
                )
            } else {
                pick_for(
                    loc,
                    "当前生态筛选下暂无已安装工具包",
                    "No installed packages matched the selected ecosystem",
                )
            };
            div()
                .py(px(16.0))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.0))
                .text_color(p.text_subtle)
                .child(empty_msg)
                .into_any_element()
        } else {
            div()
                .id("tc-drawer-list-scroll")
                .max_h(px(240.0))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(5.0))
                .children(filtered.into_iter().map(|entry| {
                    let cur_ver = format_ver_label(&entry.current_version);
                    let target_badge = entry
                        .target_version
                        .as_deref()
                        .map(|tv| format!("→ {}", format_ver_label(tv)));
                    div()
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(8.0))
                        .bg(p.surface_elevated)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text)
                                        .truncate()
                                        .child(entry.name.clone()),
                                )
                                .child(badge(entry.ecosystem.clone(), p.track, p.text_muted)),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(p.text_muted)
                                        .child(cur_ver),
                                )
                                .when_some(target_badge, |d, tb| {
                                    d.child(badge(tb, p.accent_soft, p.accent_text))
                                }),
                        )
                }))
                .into_any_element()
        };

        div()
            .w_full()
            .rounded(px(10.0))
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .p(px(10.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(toolbar)
            .child(body)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reset_drawer_state_for_test() {
        DRAWER_STATE.with(|s| {
            *s.borrow_mut() = ToolchainDrawerState::default();
        });
    }

    #[test]
    fn drawer_toggle_and_eco_pill_transitions() {
        reset_drawer_state_for_test();
        let snap0 = drawer_snapshot();
        assert!(!snap0.expanded);
        assert!(snap0.selected_eco.is_none());

        let (expanded, need_load) = toggle_drawer_expanded();
        assert!(expanded);
        assert!(need_load);

        // 点击生态徽章切换到对应生态筛选
        let _ = select_or_toggle_eco("Cargo");
        let snap1 = drawer_snapshot();
        assert!(snap1.expanded);
        assert_eq!(snap1.selected_eco.as_deref(), Some("Cargo"));

        // 再次点击同生态徽章应清除筛选但保持展开
        let _ = select_or_toggle_eco("cargo");
        let snap2 = drawer_snapshot();
        assert!(snap2.expanded);
        assert!(snap2.selected_eco.is_none());

        toggle_only_updatable();
        assert!(drawer_snapshot().only_updatable);

        let (expanded_after, _) = toggle_drawer_expanded();
        assert!(!expanded_after);
    }

    #[test]
    fn apply_loaded_entries_rejects_stale_sequence() {
        reset_drawer_state_for_test();
        let seq1 = begin_load(true).expect("first load seq");
        // 模拟新一轮刷新抢占 seq
        DRAWER_STATE.with(|s| {
            s.borrow_mut().loading = false;
        });
        let seq2 = begin_load(true).expect("second load seq");
        assert!(seq2 > seq1);

        let stale_entries = vec![ToolchainPackageEntry {
            ecosystem: "Cargo".into(),
            name: "old".into(),
            current_version: "0.1.0".into(),
            upgrade_spec: "cargo:old".into(),
            target_version: None,
        }];
        assert!(!apply_loaded_entries(seq1, stale_entries));
        assert!(drawer_snapshot().loading);

        let fresh_entries = vec![ToolchainPackageEntry {
            ecosystem: "Cargo".into(),
            name: "ripgrep".into(),
            current_version: "14.1.0".into(),
            upgrade_spec: "cargo:ripgrep".into(),
            target_version: Some("14.1.1".into()),
        }];
        assert!(apply_loaded_entries(seq2, fresh_entries));
        let snap = drawer_snapshot();
        assert!(!snap.loading);
        assert!(snap.loaded);
        assert_eq!(snap.entries.len(), 1);
        assert_eq!(snap.entries[0].name, "ripgrep");
    }
}
