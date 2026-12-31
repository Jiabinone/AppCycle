use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use appcycle_core::AppEntry;
use appcycle_core::i18n::{Locale, pick_for};
use appcycle_core::process::copy_to_clipboard;
use appcycle_core::scanner::capabilities::{
    AppCapabilitiesReport, format_app_capabilities_markdown, inspect_app_capabilities,
    pretty_app_category,
};
use gpui::{
    Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::current_locale;
use crate::theme::Palette;
use crate::ui::badge;

const DEFAULT_VISIBLE_EXTENSIONS: usize = 18;
const DEFAULT_VISIBLE_UTIS: usize = 8;

#[derive(Default)]
struct CapabilitiesUiState {
    expanded_app_path: Option<String>,
    loading_paths: HashSet<String>,
    cache: HashMap<String, Result<AppCapabilitiesReport, String>>,
    show_all_extensions: bool,
}

static CAPABILITIES_UI_STATE: OnceLock<Mutex<CapabilitiesUiState>> = OnceLock::new();

fn with_ui_state<R>(f: impl FnOnce(&mut CapabilitiesUiState) -> R) -> R {
    let lock = CAPABILITIES_UI_STATE.get_or_init(|| Mutex::new(CapabilitiesUiState::default()));
    let mut guard = match lock.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    f(&mut guard)
}

#[derive(Clone)]
struct CapabilitiesCardSnapshot {
    expanded: bool,
    loading: bool,
    show_all_extensions: bool,
    report: Option<Result<AppCapabilitiesReport, String>>,
}

fn read_card_snapshot(app_path: &str) -> CapabilitiesCardSnapshot {
    with_ui_state(|st| {
        let expanded = st.expanded_app_path.as_deref() == Some(app_path);
        CapabilitiesCardSnapshot {
            expanded,
            loading: st.loading_paths.contains(app_path),
            show_all_extensions: expanded && st.show_all_extensions,
            report: st.cache.get(app_path).cloned(),
        }
    })
}

fn toggle_btn_label(loc: Locale, snap: &CapabilitiesCardSnapshot) -> &'static str {
    if snap.loading {
        pick_for(loc, "解析中…", "Inspecting…")
    } else if snap.expanded {
        pick_for(loc, "收起", "Collapse")
    } else if snap.report.is_some() {
        pick_for(loc, "展开", "Expand")
    } else {
        pick_for(loc, "透视能力", "Inspect")
    }
}

fn collapsed_summary_badge(loc: Locale, report: &AppCapabilitiesReport) -> String {
    let (schemes, exts) = (report.url_schemes.len(), report.documents.extensions.len());
    match loc {
        Locale::ZhHans => format!("{schemes} 协议 · {exts} 扩展名"),
        Locale::En => format!("{schemes} schemes · {exts} ext"),
    }
}

fn visible_extensions_slice(exts: &[String], show_all: bool) -> (&[String], usize) {
    let limit = if show_all {
        exts.len()
    } else {
        exts.len().min(DEFAULT_VISIBLE_EXTENSIONS)
    };
    (&exts[..limit], exts.len().saturating_sub(limit))
}

fn visible_utis_slice(utis: &[String]) -> (&[String], usize) {
    let limit = utis.len().min(DEFAULT_VISIBLE_UTIS);
    (&utis[..limit], utis.len().saturating_sub(limit))
}

fn col_gap(gap: f32) -> Div {
    div().flex().flex_col().gap(px(gap))
}

fn row_between(gap: f32) -> Div {
    div().flex().items_center().justify_between().gap(px(gap))
}

fn text_note(text: impl Into<String>, size: f32, color: Rgba) -> Div {
    div()
        .text_size(px(size))
        .text_color(color)
        .child(text.into())
}

fn action_pill(id: &'static str, label: impl Into<String>, p: Palette) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .cursor_pointer()
        .px(px(8.0))
        .py(px(4.0))
        .rounded(px(6.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .text_size(px(11.0))
        .text_color(p.text_muted)
        .whitespace_nowrap()
        .hover(move |s| {
            s.bg(p.surface_hover)
                .border_color(p.accent)
                .text_color(p.text)
        })
        .child(label.into())
}

impl AppCycleView {
    pub(crate) fn toggle_or_inspect_capabilities(
        &mut self,
        app: &AppEntry,
        cx: &mut Context<Self>,
    ) {
        let key = app.path.clone();
        let (should_fetch, is_loading) = with_ui_state(|st| {
            if st.expanded_app_path.as_deref() == Some(key.as_str()) {
                st.expanded_app_path = None;
                st.show_all_extensions = false;
                (false, st.loading_paths.contains(&key))
            } else {
                st.expanded_app_path = Some(key.clone());
                st.show_all_extensions = false;
                let missing = !st.cache.contains_key(&key);
                let loading = st.loading_paths.contains(&key);
                (missing && !loading, loading)
            }
        });
        if should_fetch && !is_loading {
            self.trigger_inspect_capabilities(app, cx);
        } else {
            cx.notify();
        }
    }

    pub(crate) fn trigger_inspect_capabilities(&mut self, app: &AppEntry, cx: &mut Context<Self>) {
        let key = app.path.clone();
        if key.trim().is_empty() {
            return;
        }
        let already_loading = with_ui_state(|st| {
            st.expanded_app_path = Some(key.clone());
            !st.loading_paths.insert(key.clone())
        });
        if already_loading {
            return;
        }
        cx.notify();

        let (scan_path, app_name, bundle_id) =
            (PathBuf::from(&key), app.name.clone(), app.bundle_id.clone());
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { inspect_app_capabilities(&scan_path, &app_name, &bundle_id) })
                .await;
            with_ui_state(|st| {
                st.loading_paths.remove(&key);
                st.cache.insert(key, res);
            });
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    pub(crate) fn copy_url_scheme_action(&mut self, scheme: &str, cx: &mut Context<Self>) {
        let loc = current_locale();
        let uri = format!("{scheme}://");
        match copy_to_clipboard(&uri) {
            Ok(()) => self.set_toast(
                match loc {
                    Locale::ZhHans => format!("已复制协议 {uri}"),
                    Locale::En => format!("Copied {uri}"),
                },
                cx,
            ),
            Err(e) => self.set_toast(
                format!("{}: {e}", pick_for(loc, "复制失败", "Copy failed")),
                cx,
            ),
        }
    }

    pub(crate) fn copy_capabilities_markdown_action(
        &mut self,
        app: &AppEntry,
        report: &AppCapabilitiesReport,
        cx: &mut Context<Self>,
    ) {
        let loc = current_locale();
        let md = format_app_capabilities_markdown(report, loc);
        match copy_to_clipboard(&md) {
            Ok(()) => self.set_toast(
                match loc {
                    Locale::ZhHans => format!("已复制「{}」协议与文档能力报告", app.name),
                    Locale::En => format!("Copied capabilities report for {}", app.name),
                },
                cx,
            ),
            Err(e) => self.set_toast(
                format!("{}: {e}", pick_for(loc, "复制失败", "Copy failed")),
                cx,
            ),
        }
    }

    pub(crate) fn render_app_capabilities_card(
        &self,
        app: &AppEntry,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (p, loc, snap) = (self.p(), current_locale(), read_card_snapshot(&app.path));
        let (app_toggle, app_retry, app_copy) = (app.clone(), app.clone(), app.clone());
        let cached_summary = match &snap.report {
            Some(Ok(rep)) if !snap.expanded => Some((
                collapsed_summary_badge(loc, rep),
                !rep.url_schemes.is_empty(),
            )),
            _ => None,
        };

        let header = row_between(8.0)
            .child(
                col_gap(2.0)
                    .flex_1()
                    .min_w(px(0.0))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(pick_for(
                                        loc,
                                        "协议与文档能力",
                                        "URL Schemes & File Types",
                                    )),
                            )
                            .children(cached_summary.map(|(lbl, accent)| {
                                if accent {
                                    badge(lbl, p.accent_soft, p.accent_text)
                                } else {
                                    badge(lbl, p.surface, p.text_muted)
                                }
                            })),
                    )
                    .children((!snap.expanded).then(|| {
                        text_note(
                            pick_for(
                                loc,
                                "按需解析 URL Schemes、支持文件类型与 Info.plist 环境标记",
                                "Inspect URL schemes, supported file types & plist flags",
                            ),
                            10.0,
                            p.text_subtle,
                        )
                    })),
            )
            .child(
                div()
                    .id("btn-toggle-app-capabilities")
                    .flex_shrink_0()
                    .cursor_pointer()
                    .px(px(9.0))
                    .py(px(4.0))
                    .rounded(px(7.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border_strong)
                    .text_size(px(11.0))
                    .text_color(p.text)
                    .whitespace_nowrap()
                    .hover(|s| s.bg(p.surface_hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_or_inspect_capabilities(&app_toggle, cx);
                    }))
                    .child(toggle_btn_label(loc, &snap)),
            );

        let card = col_gap(8.0)
            .p(px(12.0))
            .rounded(px(10.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border)
            .child(header);

        if !snap.expanded {
            return card;
        }
        if snap.loading && snap.report.is_none() {
            return card.child(text_note(
                pick_for(
                    loc,
                    "正在只读解析 Info.plist 协议与文档能力…",
                    "Reading Info.plist schemes & document types…",
                ),
                11.0,
                p.text_muted,
            ));
        }

        match snap.report {
            None => card,
            Some(Err(err_msg)) => card.child(
                row_between(8.0)
                    .p(px(9.0))
                    .rounded(px(8.0))
                    .bg(p.warning_soft)
                    .child(text_note(err_msg, 11.0, p.warning).flex_1().min_w(px(0.0)))
                    .child(
                        action_pill(
                            "btn-retry-app-capabilities",
                            pick_for(loc, "重试", "Retry"),
                            p,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.trigger_inspect_capabilities(&app_retry, cx);
                        })),
                    ),
            ),
            Some(Ok(report)) => render_capabilities_body(
                card,
                &app_copy,
                &report,
                snap.show_all_extensions,
                loc,
                p,
                cx,
            ),
        }
    }
}

fn render_capabilities_body(
    card: Div,
    app: &AppEntry,
    report: &AppCapabilitiesReport,
    show_all_extensions: bool,
    loc: Locale,
    p: Palette,
    cx: &mut Context<AppCycleView>,
) -> Div {
    let (report_copy, app_copy) = (report.clone(), app.clone());
    let mut meta = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.0));
    if let Some(ver) = &report.min_macos_version {
        meta = meta.child(badge(format!("macOS ≥ {ver}"), p.surface, p.text_muted));
    }
    if let Some(cat) = &report.category_raw {
        meta = meta.child(badge(
            pretty_app_category(cat, loc),
            p.surface,
            p.text_muted,
        ));
    }
    if report.is_agent_ui_element {
        meta = meta.child(badge(
            pick_for(loc, "菜单栏代理 (LSUIElement)", "Agent App (LSUIElement)"),
            p.accent_soft,
            p.accent_text,
        ));
    }
    if report.is_background_only {
        meta = meta.child(badge(
            pick_for(loc, "纯后台 (LSBackgroundOnly)", "Background Only"),
            p.warning_soft,
            p.warning,
        ));
    }
    if report.high_resolution_capable == Some(true) {
        meta = meta.child(badge("Retina", p.surface, p.text_subtle));
    }
    if report.auto_graphics_switching == Some(true) {
        meta = meta.child(badge(
            pick_for(loc, "自动切换显卡", "Auto GPU"),
            p.surface,
            p.text_subtle,
        ));
    }

    let top_bar = row_between(8.0).child(meta).child(
        action_pill(
            "btn-copy-app-capabilities",
            pick_for(loc, "复制报告", "Copy Report"),
            p,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.copy_capabilities_markdown_action(&app_copy, &report_copy, cx);
        })),
    );

    let scheme_body =
        if report.url_schemes.is_empty() {
            text_note(
                pick_for(
                    loc,
                    "未在 Info.plist 声明自定义 URL 协议",
                    "No custom URL schemes declared in Info.plist",
                ),
                11.0,
                p.text_subtle,
            )
        } else {
            div().flex().flex_wrap().gap(px(6.0)).children(
                report.url_schemes.iter().enumerate().map(|(idx, entry)| {
                    let scheme_c = entry.scheme.clone();
                    div()
                        .id(("cap-url-scheme", idx))
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(6.0))
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .text_size(px(11.0))
                        .text_color(p.accent_text)
                        .hover(|s| s.bg(p.surface_hover).border_color(p.accent))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.copy_url_scheme_action(&scheme_c, cx);
                        }))
                        .child(format!("{}://", entry.scheme))
                }),
            )
        };

    let scheme_section = col_gap(5.0)
        .child(
            row_between(8.0)
                .child(
                    text_note(
                        match loc {
                            Locale::ZhHans => format!("URL 协议 ({})", report.url_schemes.len()),
                            Locale::En => format!("URL Schemes ({})", report.url_schemes.len()),
                        },
                        11.0,
                        p.text_muted,
                    )
                    .font_weight(FontWeight::MEDIUM),
                )
                .children((!report.url_schemes.is_empty()).then(|| {
                    text_note(
                        pick_for(loc, "点击胶囊复制协议", "Click pill to copy"),
                        10.0,
                        p.text_subtle,
                    )
                })),
        )
        .child(scheme_body);

    let docs = &report.documents;
    let (visible_exts, remaining_exts) =
        visible_extensions_slice(&docs.extensions, show_all_extensions);
    let (visible_utis, remaining_utis) = visible_utis_slice(&docs.content_types);

    let mut doc_section = col_gap(6.0).child(
        row_between(8.0)
            .child(
                text_note(
                    match loc {
                        Locale::ZhHans => {
                            format!("支持文件类型 ({} 扩展名)", docs.extensions.len())
                        }
                        Locale::En => {
                            format!("Supported File Types ({} ext)", docs.extensions.len())
                        }
                    },
                    11.0,
                    p.text_muted,
                )
                .font_weight(FontWeight::MEDIUM),
            )
            .children((docs.total_declarations > 0).then(|| {
                badge(
                    format!(
                        "Editor {} · Viewer {}",
                        docs.editor_count, docs.viewer_count
                    ),
                    p.surface,
                    p.text_subtle,
                )
            })),
    );

    if docs.extensions.is_empty() && docs.content_types.is_empty() {
        doc_section = doc_section.child(text_note(
            pick_for(
                loc,
                "未声明支持的文档扩展名或 UTI 类型",
                "No supported file extensions or UTIs declared",
            ),
            11.0,
            p.text_subtle,
        ));
    } else {
        if !visible_exts.is_empty() {
            let mut ext_wrap = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(5.0))
                .children(
                    visible_exts
                        .iter()
                        .map(|ext| badge(format!(".{ext}"), p.surface, p.text)),
                );
            if remaining_exts > 0
                || (show_all_extensions && docs.extensions.len() > DEFAULT_VISIBLE_EXTENSIONS)
            {
                let toggle_text = if show_all_extensions {
                    pick_for(loc, "收起", "Show Less").to_string()
                } else {
                    match loc {
                        Locale::ZhHans => format!("展开全部 (+{remaining_exts})"),
                        Locale::En => format!("Show All (+{remaining_exts})"),
                    }
                };
                ext_wrap = ext_wrap.child(
                    div()
                        .id("btn-toggle-cap-extensions")
                        .cursor_pointer()
                        .px(px(7.0))
                        .py(px(2.0))
                        .rounded(px(6.0))
                        .bg(p.accent_soft)
                        .text_size(px(10.0))
                        .text_color(p.accent_text)
                        .on_click(cx.listener(|_, _, _, cx| {
                            with_ui_state(|st| st.show_all_extensions = !st.show_all_extensions);
                            cx.notify();
                        }))
                        .child(toggle_text),
                );
            }
            doc_section = doc_section.child(ext_wrap);
        }
        if !visible_utis.is_empty() {
            let mut uti_wrap = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(5.0))
                .child(text_note("UTI:", 10.0, p.text_subtle))
                .children(
                    visible_utis
                        .iter()
                        .map(|uti| badge(uti.clone(), p.surface, p.text_muted)),
                );
            if remaining_utis > 0 {
                uti_wrap =
                    uti_wrap.child(text_note(format!("+{remaining_utis}"), 10.0, p.text_subtle));
            }
            doc_section = doc_section.child(uti_wrap);
        }
    }

    card.child(top_bar).child(scheme_section).child(doc_section)
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::scanner::capabilities::DocumentTypeSummary;

    #[test]
    fn toggle_btn_labels_cover_all_states_in_zh_and_en() {
        let snap = |expanded, loading, has_rep: bool| CapabilitiesCardSnapshot {
            expanded,
            loading,
            show_all_extensions: false,
            report: has_rep.then(|| Err("err".to_string())),
        };
        assert_eq!(
            toggle_btn_label(Locale::ZhHans, &snap(false, false, false)),
            "透视能力"
        );
        assert_eq!(
            toggle_btn_label(Locale::En, &snap(false, false, false)),
            "Inspect"
        );
        assert_eq!(
            toggle_btn_label(Locale::ZhHans, &snap(true, true, false)),
            "解析中…"
        );
        assert_eq!(
            toggle_btn_label(Locale::En, &snap(true, true, false)),
            "Inspecting…"
        );
        assert_eq!(
            toggle_btn_label(Locale::ZhHans, &snap(true, false, true)),
            "收起"
        );
        assert_eq!(
            toggle_btn_label(Locale::En, &snap(true, false, true)),
            "Collapse"
        );
        assert_eq!(
            toggle_btn_label(Locale::ZhHans, &snap(false, false, true)),
            "展开"
        );
        assert_eq!(
            toggle_btn_label(Locale::En, &snap(false, false, true)),
            "Expand"
        );
    }

    #[test]
    fn extensions_and_utis_slices_cap_correctly() {
        let exts: Vec<String> = (0..25).map(|i| format!("ext{i}")).collect();
        let (head, rem) = visible_extensions_slice(&exts, false);
        assert_eq!((head.len(), rem), (DEFAULT_VISIBLE_EXTENSIONS, 7));
        let (all, rem_all) = visible_extensions_slice(&exts, true);
        assert_eq!((all.len(), rem_all), (25, 0));

        let utis: Vec<String> = (0..11).map(|i| format!("public.type.{i}")).collect();
        let (u_head, u_rem) = visible_utis_slice(&utis);
        assert_eq!((u_head.len(), u_rem), (DEFAULT_VISIBLE_UTIS, 3));
    }

    #[test]
    fn collapsed_summary_badge_formats_bilingual_counts() {
        let rep = AppCapabilitiesReport {
            documents: DocumentTypeSummary {
                extensions: vec!["md".into(), "rs".into()],
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(
            collapsed_summary_badge(Locale::ZhHans, &rep),
            "0 协议 · 2 扩展名"
        );
        assert_eq!(
            collapsed_summary_badge(Locale::En, &rep),
            "0 schemes · 2 ext"
        );
    }
}
