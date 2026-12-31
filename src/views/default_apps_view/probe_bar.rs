use std::cell::RefCell;

use appcycle_core::HistoryKind;
use appcycle_core::default_apps::{
    CustomHandlerProbeResult, DefaultAppSlot, ProbeTargetKind, is_code_text_slot,
    probe_custom_handler, set_custom_handler,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Rgba, Stateful, StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, card};

pub(crate) const QUICK_PROBE_TARGETS: &[&str] = &[
    ".rs", ".toml", ".ts", ".py", ".log", ".webp", ".mkv", "ssh://",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DefaultAppCategoryFilter {
    #[default]
    All,
    WebMail,
    CodeDocs,
    MediaArchives,
}

impl DefaultAppCategoryFilter {
    pub(crate) const ALL_VARIANTS: [Self; 4] = [
        Self::All,
        Self::WebMail,
        Self::CodeDocs,
        Self::MediaArchives,
    ];

    pub(crate) fn label(self, loc: Locale) -> &'static str {
        match self {
            Self::All => pick_for(loc, "全部", "All"),
            Self::WebMail => pick_for(loc, "浏览器与邮件", "Web & Mail"),
            Self::CodeDocs => pick_for(loc, "代码与文档", "Code & Docs"),
            Self::MediaArchives => pick_for(loc, "媒体与归档", "Media & Archives"),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ProbeBarState {
    pub(crate) category_filter: DefaultAppCategoryFilter,
    pub(crate) active_target: Option<String>,
    pub(crate) probe_result: Option<CustomHandlerProbeResult>,
    pub(crate) probe_error: Option<String>,
    pub(crate) probing: bool,
    pub(crate) applying_bundle_id: Option<String>,
}

thread_local! {
    static PROBE_BAR_STATE: RefCell<ProbeBarState> = RefCell::new(ProbeBarState::default());
}

fn with_probe_state<R>(f: impl FnOnce(&mut ProbeBarState) -> R) -> R {
    PROBE_BAR_STATE.with(|cell| f(&mut cell.borrow_mut()))
}

pub(crate) fn current_category_filter() -> DefaultAppCategoryFilter {
    with_probe_state(|s| s.category_filter)
}

pub(crate) fn set_category_filter(filter: DefaultAppCategoryFilter) {
    with_probe_state(|s| s.category_filter = filter);
}

pub(crate) fn reset_probe_state() {
    with_probe_state(|s| {
        s.active_target = None;
        s.probe_result = None;
        s.probe_error = None;
        s.probing = false;
        s.applying_bundle_id = None;
    });
}

pub(crate) fn begin_probe_loading(target: &str) {
    with_probe_state(|s| {
        s.active_target = Some(target.to_string());
        s.probe_error = None;
        s.probing = true;
    });
}

pub(crate) fn finish_probe_result(res: Result<CustomHandlerProbeResult, String>) {
    with_probe_state(|s| {
        s.probing = false;
        match res {
            Ok(data) => {
                s.active_target = Some(data.raw_input.clone());
                s.probe_result = Some(data);
                s.probe_error = None;
            }
            Err(err) => {
                s.probe_result = None;
                s.probe_error = Some(err);
            }
        }
    });
}

pub(crate) fn matches_category_filter(
    slot: &DefaultAppSlot,
    filter: DefaultAppCategoryFilter,
) -> bool {
    match filter {
        DefaultAppCategoryFilter::All => true,
        DefaultAppCategoryFilter::WebMail => matches!(slot.id.as_str(), "https" | "mailto"),
        DefaultAppCategoryFilter::CodeDocs => is_code_text_slot(&slot.id),
        DefaultAppCategoryFilter::MediaArchives => {
            !matches!(slot.id.as_str(), "https" | "mailto") && !is_code_text_slot(&slot.id)
        }
    }
}

pub(crate) fn filter_slots_by_category(
    slots: &[DefaultAppSlot],
    filter: DefaultAppCategoryFilter,
) -> Vec<DefaultAppSlot> {
    slots
        .iter()
        .filter(|slot| matches_category_filter(slot, filter))
        .cloned()
        .collect()
}

pub(crate) fn count_slots_in_category(
    slots: &[DefaultAppSlot],
    filter: DefaultAppCategoryFilter,
) -> usize {
    slots
        .iter()
        .filter(|slot| matches_category_filter(slot, filter))
        .count()
}

fn probe_kind_label(kind: ProbeTargetKind, loc: Locale) -> &'static str {
    match kind {
        ProbeTargetKind::FileExtension => pick_for(loc, "扩展名", "Extension"),
        ProbeTargetKind::Uti => "UTI",
        ProbeTargetKind::UrlScheme => pick_for(loc, "URL 协议", "URL Scheme"),
    }
}

fn pill_chip(
    id: impl Into<ElementId>,
    active: bool,
    inactive_bg: Rgba,
    inactive_fg: Rgba,
    p: Palette,
) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .whitespace_nowrap()
        .flex_shrink_0()
        .cursor_pointer()
        .px(px(9.0))
        .py(px(4.0))
        .rounded(px(7.0))
        .border_1()
        .border_color(if active { p.accent } else { p.border })
        .bg(if active { p.accent_soft } else { inactive_bg })
        .text_size(px(11.0))
        .text_color(if active { p.accent_text } else { inactive_fg })
}

impl AppCycleView {
    pub(crate) fn trigger_probe_target(&mut self, raw_input: String, cx: &mut Context<Self>) {
        if with_probe_state(|s| s.probing || s.applying_bundle_id.is_some()) {
            return;
        }
        let trimmed = raw_input.trim().to_string();
        begin_probe_loading(&trimmed);
        let apps = self.apps.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move { probe_custom_handler(&trimmed, &apps) })
                .await;
            let _ = this.update(cx, |_, cx| {
                finish_probe_result(outcome);
                cx.notify();
            });
        })
        .detach();
    }

    fn trigger_apply_probed_handler(
        &mut self,
        resolved_spec: String,
        is_url_scheme: bool,
        bundle_id: String,
        display_name: String,
        raw_label: String,
        cx: &mut Context<Self>,
    ) {
        if with_probe_state(|s| s.probing || s.applying_bundle_id.is_some()) {
            return;
        }
        with_probe_state(|s| s.applying_bundle_id = Some(bundle_id.clone()));
        let apps = self.apps.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let (spec_bg, bid_bg, raw_bg) =
                (resolved_spec.clone(), bundle_id.clone(), raw_label.clone());
            let (set_res, refreshed) = cx
                .background_executor()
                .spawn(async move {
                    let res = set_custom_handler(&spec_bg, is_url_scheme, &bid_bg);
                    let probe = res
                        .is_ok()
                        .then(|| probe_custom_handler(&raw_bg, &apps).ok())
                        .flatten();
                    (res, probe)
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                with_probe_state(|s| {
                    s.applying_bundle_id = None;
                    if let Some(updated) = refreshed {
                        s.probe_result = Some(updated);
                        s.probe_error = None;
                    }
                });
                let loc = current_locale();
                match set_res {
                    Ok(()) => {
                        let title = match loc {
                            Locale::ZhHans => format!("探测改绑默认应用 · {raw_label}"),
                            Locale::En => format!("Updated handler via probe · {raw_label}"),
                        };
                        let toast = match loc {
                            Locale::ZhHans => {
                                format!("已将「{raw_label}」默认打开方式设为 {display_name}")
                            }
                            Locale::En => {
                                format!("Set default handler for \"{raw_label}\" to {display_name}")
                            }
                        };
                        view.push_history(
                            HistoryKind::Config,
                            title,
                            format!("{display_name} ({bundle_id}) → {resolved_spec}"),
                            None,
                        );
                        view.set_toast(toast, cx);
                        view.refresh_default_apps(cx);
                    }
                    Err(err) => view.set_toast(err, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_category_filter_bar(
        &self,
        slots: &[DefaultAppSlot],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let active_filter = current_category_filter();
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(6.0))
            .children(
                DefaultAppCategoryFilter::ALL_VARIANTS
                    .into_iter()
                    .enumerate()
                    .map(|(idx, filter)| {
                        let active = filter == active_filter;
                        let count = count_slots_in_category(slots, filter);
                        let label = if slots.is_empty() {
                            filter.label(loc).to_string()
                        } else {
                            format!("{} ({})", filter.label(loc), count)
                        };
                        pill_chip(
                            ("defapps-cat-filter", idx),
                            active,
                            p.surface,
                            p.text_muted,
                            p,
                        )
                        .font_weight(if active {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .on_click(cx.listener(move |_, _, _, cx| {
                            set_category_filter(filter);
                            cx.notify();
                        }))
                        .child(label)
                    }),
            )
            .into_any_element()
    }

    fn render_probe_result_card(
        &self,
        res: CustomHandlerProbeResult,
        applying_bid: Option<&str>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let current_bid = res.current_bundle_id.clone().unwrap_or_default();
        let resolved_spec = res.resolved_spec.clone();
        let is_url = res.is_url_scheme;
        let raw_label = res.raw_input.clone();
        let spec_badge = if is_url {
            format!("Scheme: {}", res.resolved_spec)
        } else {
            format!("UTI: {}", res.resolved_spec)
        };
        let cur_badge = match loc {
            Locale::ZhHans => format!("当前：{}", res.current_app_name),
            Locale::En => format!("Current: {}", res.current_app_name),
        };
        let mut box_el = div()
            .p(px(10.0))
            .rounded(px(8.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border_strong)
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(res.raw_input.clone()),
                            )
                            .child(badge(
                                probe_kind_label(res.kind, loc),
                                p.surface,
                                p.text_muted,
                            ))
                            .child(badge(spec_badge, p.surface, p.text_subtle)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(badge(cur_badge, p.accent_soft, p.accent_text))
                            .child(
                                pill_chip("btn-probe-res-close", false, p.surface, p.text_muted, p)
                                    .py(px(2.0))
                                    .on_click(cx.listener(|_, _, _, cx| {
                                        reset_probe_state();
                                        cx.notify();
                                    }))
                                    .child(pick_for(loc, "收起", "Close")),
                            ),
                    ),
            );
        if res.candidates.is_empty() {
            box_el = box_el.child(div().text_size(px(11.0)).text_color(p.text_muted).child(
                pick_for(
                    loc,
                    "当前系统暂无已注册可打开此类型的应用。",
                    "No registered applications found for this type.",
                ),
            ));
        } else {
            box_el = box_el.child(div().flex().flex_wrap().gap(px(6.0)).children(
                res.candidates.into_iter().enumerate().map(|(ci, cand)| {
                    let active = cand.bundle_id.eq_ignore_ascii_case(&current_bid);
                    let spec_c = resolved_spec.clone();
                    let bid_c = cand.bundle_id.clone();
                    let disp_c = cand.display_name.clone();
                    let raw_c = raw_label.clone();
                    let applying = applying_bid.is_some_and(|a| a.eq_ignore_ascii_case(&bid_c));
                    pill_chip(("btn-probe-cand", ci), active, p.surface, p.text, p)
                        .when(applying, |d| d.opacity(0.6))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !active {
                                this.trigger_apply_probed_handler(
                                    spec_c.clone(),
                                    is_url,
                                    bid_c.clone(),
                                    disp_c.clone(),
                                    raw_c.clone(),
                                    cx,
                                );
                            }
                        }))
                        .child(cand.display_name)
                }),
            ));
        }
        box_el.into_any_element()
    }

    pub(crate) fn render_probe_bar_section(&self, cx: &mut Context<Self>) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let state = with_probe_state(|s| s.clone());

        let mut container = card(p)
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(pick_for(loc, "任意扩展名 / UTI / 协议实时探测", "Live Extension / UTI / Scheme Inspector")),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .child(pick_for(
                                        loc,
                                        "点击常用后缀一键探测，或先复制 .tsx / public.json / vscode:// 后点「探测剪贴板」。",
                                        "Tap a preset or copy any .ext / UTI / scheme (e.g. .tsx, public.json, vscode://) and probe clipboard.",
                                    )),
                            ),
                    )
                    .child(
                        pill_chip("btn-probe-clipboard", true, p.surface_elevated, p.text, p)
                            .font_weight(FontWeight::MEDIUM)
                            .when(state.probing, |d| d.opacity(0.6))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let cur_loc = current_locale();
                                match Self::read_clipboard_text(cx)
                                    .map(|s| s.trim().to_string())
                                    .filter(|s| !s.is_empty())
                                {
                                    Some(clip) => this.trigger_probe_target(clip, cx),
                                    None => {
                                        finish_probe_result(Err(pick_for(
                                            cur_loc,
                                            "剪贴板为空，请先复制扩展名、UTI 或 URL 协议",
                                            "Clipboard is empty; copy an extension, UTI, or URL scheme first",
                                        )
                                        .to_string()));
                                        cx.notify();
                                    }
                                }
                            }))
                            .child(if state.probing {
                                pick_for(loc, "探测中…", "Probing…")
                            } else {
                                pick_for(loc, "探测剪贴板", "Probe Clipboard")
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap(px(6.0))
                    .children(QUICK_PROBE_TARGETS.iter().enumerate().map(|(idx, &target)| {
                        let active = state
                            .active_target
                            .as_deref()
                            .is_some_and(|a| a.eq_ignore_ascii_case(target));
                        pill_chip(("btn-probe-quick", idx), active, p.surface_elevated, p.text, p)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.trigger_probe_target(target.to_string(), cx);
                            }))
                            .child(target)
                    })),
            );

        if let Some(err) = state.probe_error {
            container = container.child(
                div()
                    .p(px(10.0))
                    .rounded(px(8.0))
                    .bg(p.danger_soft)
                    .border_1()
                    .border_color(p.danger)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(div().text_size(px(11.0)).text_color(p.danger).child(err))
                    .child(
                        pill_chip("btn-probe-err-dismiss", false, p.surface, p.text_muted, p)
                            .py(px(2.0))
                            .on_click(cx.listener(|_, _, _, cx| {
                                reset_probe_state();
                                cx.notify();
                            }))
                            .child(pick_for(loc, "关闭", "Dismiss")),
                    ),
            );
        }

        if let Some(res) = state.probe_result {
            container = container.child(self.render_probe_result_card(
                res,
                state.applying_bundle_id.as_deref(),
                cx,
            ));
        }

        container.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mock_slot(id: &str) -> DefaultAppSlot {
        DefaultAppSlot {
            id: id.to_string(),
            category: String::new(),
            label: id.to_string(),
            spec: format!("spec.{id}"),
            is_url_scheme: matches!(id, "https" | "mailto"),
            current_bundle_id: None,
            current_app_name: "System Default".to_string(),
            candidates: Vec::new(),
        }
    }

    #[test]
    fn category_filter_matches_and_counts_all_buckets() {
        let slots = vec![
            mock_slot("https"),
            mock_slot("mailto"),
            mock_slot("markdown"),
            mock_slot("yaml"),
            mock_slot("pdf"),
            mock_slot("svg"),
        ];
        assert_eq!(
            count_slots_in_category(&slots, DefaultAppCategoryFilter::All),
            6
        );
        assert_eq!(
            filter_slots_by_category(&slots, DefaultAppCategoryFilter::WebMail)
                .into_iter()
                .map(|s| s.id)
                .collect::<Vec<_>>(),
            vec!["https", "mailto"]
        );
        assert_eq!(
            filter_slots_by_category(&slots, DefaultAppCategoryFilter::CodeDocs)
                .into_iter()
                .map(|s| s.id)
                .collect::<Vec<_>>(),
            vec!["markdown", "yaml"]
        );
        assert_eq!(
            filter_slots_by_category(&slots, DefaultAppCategoryFilter::MediaArchives)
                .into_iter()
                .map(|s| s.id)
                .collect::<Vec<_>>(),
            vec!["pdf", "svg"]
        );
    }

    #[test]
    fn probe_bar_thread_local_state_transitions_cleanly() {
        reset_probe_state();
        set_category_filter(DefaultAppCategoryFilter::CodeDocs);
        assert_eq!(
            current_category_filter(),
            DefaultAppCategoryFilter::CodeDocs
        );

        begin_probe_loading(".rs");
        with_probe_state(|s| {
            assert!(s.probing);
            assert_eq!(s.active_target.as_deref(), Some(".rs"));
            assert!(s.probe_error.is_none());
        });

        finish_probe_result(Ok(CustomHandlerProbeResult {
            raw_input: ".rs".to_string(),
            kind: ProbeTargetKind::FileExtension,
            resolved_spec: "public.rust-source".to_string(),
            is_url_scheme: false,
            current_bundle_id: Some("dev.zed.Zed".to_string()),
            current_app_name: "Zed".to_string(),
            candidates: Vec::new(),
        }));
        with_probe_state(|s| {
            assert!(!s.probing);
            assert_eq!(
                s.probe_result.as_ref().map(|r| r.resolved_spec.as_str()),
                Some("public.rust-source")
            );
            assert!(s.probe_error.is_none());
        });

        finish_probe_result(Err("bad input".to_string()));
        with_probe_state(|s| {
            assert!(!s.probing);
            assert!(s.probe_result.is_none());
            assert_eq!(s.probe_error.as_deref(), Some("bad input"));
        });

        reset_probe_state();
        set_category_filter(DefaultAppCategoryFilter::All);
        with_probe_state(|s| {
            assert!(s.active_target.is_none());
            assert!(s.probe_result.is_none());
            assert!(s.probe_error.is_none());
        });
    }
}
