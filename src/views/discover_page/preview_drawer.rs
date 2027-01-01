use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use appcycle_core::discover::DiscoverItem;
use appcycle_core::discover::preview::{
    DiscoverInstallPreview, build_base_install_preview, fetch_discover_install_preview,
    format_discover_preview_markdown, resolve_brew_target,
};
use appcycle_core::process::copy_to_clipboard;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba,
    SharedString, Stateful, StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for, updates as i18n};
use crate::theme::Palette;
use crate::ui::badge;

const MAX_DISPLAY_DEPS: usize = 12;

#[derive(Default)]
struct DiscoverPreviewUiState {
    expanded_key: Option<String>,
    loading_key: Option<String>,
    cache: HashMap<String, DiscoverInstallPreview>,
}

static PREVIEW_UI_STATE: OnceLock<Mutex<DiscoverPreviewUiState>> = OnceLock::new();

fn with_preview_state<R>(f: impl FnOnce(&mut DiscoverPreviewUiState) -> R) -> R {
    let lock = PREVIEW_UI_STATE.get_or_init(|| Mutex::new(DiscoverPreviewUiState::default()));
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

// 同一安装目标可能有不同来源、别名和版本，抽屉仍需独立展开与缓存。
fn preview_item_key(item: &DiscoverItem) -> String {
    format!(
        "{:?}:{:?}:{:?}:{:?}:{:?}",
        item.source, item.id, item.name, item.version, item.badge
    )
}

pub(super) fn preview_cache_key(item_key: &str, loc: Locale, offline: bool) -> String {
    let lang = if loc == Locale::ZhHans { "zh" } else { "en" };
    format!("{item_key}|{lang}|{offline}")
}

pub(super) fn next_expanded_key(current: Option<&str>, clicked: &str) -> Option<String> {
    (current != Some(clicked)).then(|| clicked.to_string())
}

pub(super) fn slice_dependencies_for_display(deps: &[String]) -> (&[String], usize) {
    let shown = deps.len().min(MAX_DISPLAY_DEPS);
    (&deps[..shown], deps.len().saturating_sub(MAX_DISPLAY_DEPS))
}

#[derive(Clone, Copy)]
enum CopyKind {
    Command,
    Brewfile,
    Summary,
}

fn format_copy_toast(kind: CopyKind, name: &str, loc: Locale) -> String {
    match (kind, loc) {
        (CopyKind::Command, Locale::ZhHans) => format!("已复制 {name} 的安装命令到剪贴板"),
        (CopyKind::Command, Locale::En) => format!("Copied install command for {name}"),
        (CopyKind::Brewfile, Locale::ZhHans) => format!("已复制 {name} 的 Brewfile 声明到剪贴板"),
        (CopyKind::Brewfile, Locale::En) => format!("Copied Brewfile entry for {name}"),
        (CopyKind::Summary, Locale::ZhHans) => format!("已复制 {name} 的预检报告 (Markdown)"),
        (CopyKind::Summary, Locale::En) => format!("Copied pre-install report for {name}"),
    }
}

fn txt(size: f32, color: Rgba, content: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(size))
        .text_color(color)
        .child(content.into())
}

fn action_pill(
    id: impl Into<SharedString>,
    label: impl Into<String>,
    p: Palette,
    active: bool,
) -> Stateful<Div> {
    let (bd, bg, fg, fw) = if active {
        (p.accent, p.accent_soft, p.accent_text, FontWeight::MEDIUM)
    } else {
        (
            p.border,
            p.surface_elevated,
            p.text_muted,
            FontWeight::NORMAL,
        )
    };
    div()
        .id(id.into())
        .cursor_pointer()
        .flex_shrink_0()
        .whitespace_nowrap()
        .px(px(10.0))
        .py(px(5.0))
        .rounded(px(7.0))
        .border_1()
        .border_color(bd)
        .bg(bg)
        .text_size(px(11.0))
        .font_weight(fw)
        .text_color(fg)
        .hover(move |s| s.border_color(p.accent).text_color(p.text))
        .child(label.into())
}

fn render_header_badges(
    preview: &DiscoverInstallPreview,
    is_loading: bool,
    p: Palette,
    loc: Locale,
) -> Vec<AnyElement> {
    let mut items = Vec::new();
    if is_loading {
        let lbl = pick_for(
            loc,
            "正在读取 Homebrew 实时详情…",
            "Loading live Homebrew info…",
        );
        items.push(badge(lbl, p.accent_soft, p.accent_text).into_any_element());
    } else if preview.brew_metadata_loaded {
        let lbl = pick_for(loc, "Homebrew 实时元数据", "Live Brew Info");
        items.push(badge(lbl, p.success_soft, p.success).into_any_element());
    }
    let meta = [
        preview.tap.as_ref().map(|t| format!("Tap: {t}")),
        preview
            .license
            .as_ref()
            .map(|l| format!("{}: {l}", pick_for(loc, "许可证", "License"))),
        preview
            .download_host
            .as_ref()
            .map(|h| format!("{}: {h}", pick_for(loc, "来源域名", "Host"))),
    ];
    for label in meta.into_iter().flatten() {
        items.push(badge(label, p.track, p.text_muted).into_any_element());
    }
    items
}

fn render_deps_row(deps: &[String], p: Palette, loc: Locale) -> AnyElement {
    let (deps_shown, deps_extra) = slice_dependencies_for_display(deps);
    let title = format!(
        "{} ({}):",
        pick_for(loc, "直接依赖", "Dependencies"),
        deps.len()
    );
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(5.0))
        .child(txt(11.0, p.text_subtle, title))
        .children(
            deps_shown
                .iter()
                .map(|dep| badge(dep.clone(), p.surface, p.text_muted)),
        )
        .when(deps_extra > 0, |row| {
            let more = match loc {
                Locale::ZhHans => format!("+{deps_extra} 项"),
                Locale::En => format!("+{deps_extra} more"),
            };
            row.child(badge(more, p.surface, p.text_subtle))
        })
        .into_any_element()
}

fn render_caveats_box(idx: usize, caveats: String, p: Palette) -> AnyElement {
    div()
        .rounded(px(8.0))
        .bg(p.warning_soft)
        .border_1()
        .border_color(p.warning)
        .p(px(10.0))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(txt(11.0, p.warning, "Caveats").font_weight(FontWeight::SEMIBOLD))
        .child(
            div()
                .id(("discover-preview-caveats", idx))
                .max_h(px(110.0))
                .overflow_y_scroll()
                .text_size(px(11.0))
                .text_color(p.text)
                .child(caveats),
        )
        .into_any_element()
}

impl AppCycleView {
    fn copy_preview_payload(
        &mut self,
        text: &str,
        kind: CopyKind,
        name: &str,
        cx: &mut Context<Self>,
    ) {
        let loc = current_locale();
        match copy_to_clipboard(text) {
            Ok(()) => self.set_toast(format_copy_toast(kind, name, loc), cx),
            Err(err) => self.set_toast(i18n::toast_action_failed(loc, &err), cx),
        }
    }

    pub(super) fn toggle_discover_preview(&mut self, item: &DiscoverItem, cx: &mut Context<Self>) {
        let item_key = preview_item_key(item);
        let (loc, offline) = (current_locale(), self.settings.offline_mode);
        let ck = preview_cache_key(&item_key, loc, offline);

        let (expanded, already_cached) = with_preview_state(|st| {
            let next = next_expanded_key(st.expanded_key.as_deref(), &item_key);
            st.expanded_key = next.clone();
            (next.is_some(), st.cache.contains_key(&ck))
        });
        if !expanded || already_cached {
            cx.notify();
            return;
        }
        if offline || resolve_brew_target(item).is_none() {
            let resolved = fetch_discover_install_preview(item, offline, loc);
            with_preview_state(|st| {
                st.cache.insert(ck, resolved);
            });
            cx.notify();
            return;
        }

        let base = build_base_install_preview(item, loc);
        let ck_bg = ck.clone();
        with_preview_state(|st| {
            st.cache.entry(ck.clone()).or_insert(base);
            st.loading_key = Some(ck);
        });
        cx.notify();

        let item_bg = item.clone();
        cx.spawn(async move |this, cx| {
            let fetched = cx
                .background_executor()
                .spawn(async move { fetch_discover_install_preview(&item_bg, offline, loc) })
                .await;
            let _ = this.update(cx, |_view, cx| {
                with_preview_state(|st| {
                    st.cache.insert(ck_bg.clone(), fetched);
                    if st.loading_key.as_deref() == Some(ck_bg.as_str()) {
                        st.loading_key = None;
                    }
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn render_discover_inspect_button(
        &self,
        idx: usize,
        item: &DiscoverItem,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (p, loc) = (self.p(), current_locale());
        let item_key = preview_item_key(item);
        let expanded = with_preview_state(|st| st.expanded_key.as_deref() == Some(&item_key));
        let label = if expanded {
            pick_for(loc, "收起", "Hide")
        } else {
            pick_for(loc, "详情", "Inspect")
        };
        let item_click = item.clone();
        action_pill(format!("discover-inspect-{idx}"), label, p, expanded)
            .on_click(
                cx.listener(move |this, _, _, cx| this.toggle_discover_preview(&item_click, cx)),
            )
            .into_any_element()
    }

    pub(super) fn render_discover_preview_drawer(
        &self,
        idx: usize,
        item: &DiscoverItem,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (p, loc) = (self.p(), current_locale());
        let item_key = preview_item_key(item);
        let ck = preview_cache_key(&item_key, loc, self.settings.offline_mode);
        let (is_expanded, is_loading, cached) = with_preview_state(|st| {
            (
                st.expanded_key.as_deref() == Some(&item_key),
                st.loading_key.as_deref() == Some(&ck),
                st.cache.get(&ck).cloned(),
            )
        });
        if !is_expanded {
            return None;
        }

        let preview = cached.unwrap_or_else(|| build_base_install_preview(item, loc));
        let summary_preview = preview.clone();
        let note_color = if preview.brew_metadata_loaded {
            p.warning
        } else {
            p.text_muted
        };
        let snippets = [
            preview.install_command.as_ref().map(|cmd| {
                (
                    format!("discover-copy-cmd-{idx}"),
                    pick_for(loc, "终端安装命令", "Install Command"),
                    format!("$ {cmd}"),
                    cmd.clone(),
                    pick_for(loc, "复制命令", "Copy Cmd"),
                    CopyKind::Command,
                )
            }),
            preview.brewfile_line.as_ref().map(|bf| {
                (
                    format!("discover-copy-bf-{idx}"),
                    pick_for(loc, "Brewfile 声明", "Brewfile Entry"),
                    bf.clone(),
                    bf.clone(),
                    pick_for(loc, "复制 Brewfile", "Copy Brewfile"),
                    CopyKind::Brewfile,
                )
            }),
        ];
        let snippet_rows =
            snippets
                .into_iter()
                .flatten()
                .map(|(btn_id, title, disp, raw, btn_lbl, kind)| {
                    let toast_name = preview.name.clone();
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(txt(11.0, p.text_subtle, title))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .px(px(10.0))
                                        .py(px(6.0))
                                        .rounded(px(7.0))
                                        .bg(p.bg)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_size(px(11.5))
                                        .text_color(p.text)
                                        .overflow_hidden()
                                        .child(disp),
                                )
                                .child(action_pill(btn_id, btn_lbl, p, false).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.copy_preview_payload(&raw, kind, &toast_name, cx)
                                    }),
                                )),
                        )
                });

        Some(
            div()
                .id(("discover-preview-drawer", idx))
                .rounded(px(10.0))
                .bg(p.surface_elevated)
                .border_1()
                .border_color(p.border_strong)
                .p(px(12.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    txt(
                                        12.0,
                                        p.text,
                                        pick_for(loc, "安装前预检", "Pre-Install Inspect"),
                                    )
                                    .font_weight(FontWeight::SEMIBOLD),
                                )
                                .children(render_header_badges(&preview, is_loading, p, loc)),
                        )
                        .child(
                            action_pill(
                                format!("discover-copy-summary-{idx}"),
                                pick_for(loc, "复制预检报告", "Copy Summary"),
                                p,
                                false,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    let loc = current_locale();
                                    let md =
                                        format_discover_preview_markdown(&summary_preview, loc);
                                    this.copy_preview_payload(
                                        &md,
                                        CopyKind::Summary,
                                        &summary_preview.name,
                                        cx,
                                    );
                                },
                            )),
                        ),
                )
                .children(snippet_rows)
                .when(!preview.dependencies.is_empty(), |d| {
                    d.child(render_deps_row(&preview.dependencies, p, loc))
                })
                .when_some(preview.caveats.clone(), |d, caveats| {
                    d.child(render_caveats_box(idx, caveats, p))
                })
                .when_some(preview.metadata_note.clone(), |d, note| {
                    d.child(txt(11.0, note_color, note))
                })
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_rows_are_distinct_even_when_the_install_target_is_shared() {
        use appcycle_core::discover::DiscoverSource;

        let mut item = DiscoverItem {
            id: "demo".into(),
            source: DiscoverSource::Cask,
            name: "Demo".into(),
            ..Default::default()
        };
        let official = preview_item_key(&item);
        item.source = DiscoverSource::Custom;
        item.badge = Some("cask: demo".into());
        let custom = preview_item_key(&item);
        assert_ne!(official, custom);
        item.name = "Custom title".into();
        assert_ne!(custom, preview_item_key(&item));
    }

    #[test]
    fn preview_cache_key_isolates_item_locale_and_offline() {
        let a = preview_cache_key("Cask:ghostty", Locale::ZhHans, false);
        let b = preview_cache_key("Cask:ghostty", Locale::En, false);
        let c = preview_cache_key("Cask:ghostty", Locale::ZhHans, true);
        let d = preview_cache_key("Formula:ripgrep", Locale::ZhHans, false);
        assert_ne!(a, b);
        assert_ne!(a, c);
        assert_ne!(a, d);
    }

    #[test]
    fn next_expanded_key_keeps_at_most_one_item_and_toggles_off() {
        assert_eq!(
            next_expanded_key(None, "Cask:ghostty").as_deref(),
            Some("Cask:ghostty")
        );
        assert_eq!(
            next_expanded_key(Some("Cask:ghostty"), "Cask:ghostty"),
            None
        );
        assert_eq!(
            next_expanded_key(Some("Cask:ghostty"), "Formula:ripgrep").as_deref(),
            Some("Formula:ripgrep")
        );
    }

    #[test]
    fn slice_dependencies_caps_at_twelve_and_counts_remainder() {
        let deps: Vec<String> = (1..=15).map(|i| format!("dep-{i}")).collect();
        let (shown, extra) = slice_dependencies_for_display(&deps);
        assert_eq!(shown.len(), 12);
        assert_eq!(extra, 3);
        let small = vec!["pcre2".into(), "zlib".into()];
        assert_eq!(
            slice_dependencies_for_display(&small),
            (small.as_slice(), 0)
        );
    }

    #[test]
    fn copy_toast_formats_both_locales() {
        assert!(
            format_copy_toast(CopyKind::Command, "ghostty", Locale::ZhHans).contains("安装命令")
        );
        assert!(format_copy_toast(CopyKind::Brewfile, "ghostty", Locale::En).contains("Brewfile"));
        assert!(
            format_copy_toast(CopyKind::Summary, "ghostty", Locale::ZhHans).contains("Markdown")
        );
    }
}
