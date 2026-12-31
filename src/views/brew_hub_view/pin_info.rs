use std::cell::RefCell;
use std::process::Command;

use appcycle_core::HistoryKind;
use appcycle_core::brew_manage::{
    BrewPackageInfo, format_brew_package_info_markdown, inspect_brew_package_info,
    is_formula_pinned, pin_brew_formula, unpin_brew_formula,
};
use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::i18n::Locale;
use appcycle_core::plist_safe::sanitize_terminal_text;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba,
    SharedString, Stateful, StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{brew as i18n, current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, card};
use crate::views::roadmap_state::BrewHubFilter;

const MAX_DISPLAY_DEPS: usize = 12;

#[derive(Default)]
struct BrewPinInfoUiState {
    pinned_only: bool,
    inspected_info: Option<BrewPackageInfo>,
    inspecting_pkg: Option<String>,
}

thread_local! {
    static BREW_PIN_INFO_UI: RefCell<BrewPinInfoUiState> = RefCell::new(BrewPinInfoUiState::default());
}

pub(super) fn is_safe_homepage_url(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return false;
    };
    !rest.is_empty()
        && !rest.starts_with('/')
        && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

pub(super) fn is_pinned_filter_applicable(filter: BrewHubFilter, pinned: &[String]) -> bool {
    matches!(filter, BrewHubFilter::Leaves | BrewHubFilter::AutoDeps) && !pinned.is_empty()
}

pub(super) fn filter_pinned_formulas<'a>(
    items: &[&'a String],
    filter: BrewHubFilter,
    pinned_only: bool,
    pinned: &[String],
) -> Vec<&'a String> {
    if !pinned_only || !is_pinned_filter_applicable(filter, pinned) {
        return items.to_vec();
    }
    items
        .iter()
        .copied()
        .filter(|p| is_formula_pinned(p, pinned))
        .collect()
}

pub(super) fn filter_for_current_state<'a>(
    items: &[&'a String],
    filter: BrewHubFilter,
    pinned: &[String],
) -> Vec<&'a String> {
    let pinned_only = BREW_PIN_INFO_UI.with(|s| s.borrow().pinned_only);
    filter_pinned_formulas(items, filter, pinned_only, pinned)
}

pub(super) fn format_pin_err(name: &str, unpin: bool, err: &str, loc: Locale) -> String {
    let (n, e) = (sanitize_terminal_text(name), sanitize_terminal_text(err));
    match (loc, unpin) {
        (Locale::ZhHans, true) => format!("解除 {n} 版本锁定失败：{e}"),
        (Locale::ZhHans, false) => format!("锁定 {n} 版本失败：{e}"),
        (Locale::En, true) => format!("Failed to unpin {n}: {e}"),
        (Locale::En, false) => format!("Failed to pin {n}: {e}"),
    }
}

pub(super) fn hstack(gap_px: f32) -> Div {
    div().flex().items_center().gap(px(gap_px))
}

pub(super) fn txt(size: f32, color: Rgba, content: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(size))
        .text_color(color)
        .child(content.into())
}

pub(super) fn row_card(id: (&'static str, usize), p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .px(px(12.0))
        .py(px(8.0))
        .rounded(px(8.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .flex()
        .items_center()
        .justify_between()
}

/// 构造紧凑型行尾/卡片操作按钮，统一防折行与边框交互样式。
fn pill_btn(id: impl Into<SharedString>, label: impl Into<String>, p: Palette) -> Stateful<Div> {
    div()
        .id(id.into())
        .cursor_pointer()
        .flex_shrink_0()
        .whitespace_nowrap()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(6.0))
        .bg(p.surface_elevated)
        .border_1()
        .border_color(p.border)
        .text_size(px(11.0))
        .text_color(p.text_muted)
        .hover(move |s| s.border_color(p.accent).text_color(p.text))
        .child(label.into())
}

fn build_info_badges(info: &BrewPackageInfo, p: Palette, loc: Locale) -> Vec<AnyElement> {
    let kind = if info.is_cask {
        ("Cask", p.success_soft, p.success)
    } else {
        ("Formula", p.accent_soft, p.accent_text)
    };
    let mut out = vec![badge(kind.0, kind.1, kind.2).into_any_element()];

    let ver = sanitize_terminal_text(info.version.trim());
    if !ver.is_empty() {
        out.push(badge(format!("v{ver}"), p.surface_elevated, p.text).into_any_element());
    }
    let inst: Vec<String> = info
        .installed_versions
        .iter()
        .map(|v| sanitize_terminal_text(v.trim()))
        .filter(|v| !v.is_empty())
        .collect();
    if !inst.is_empty() {
        out.push(
            badge(
                format!(
                    "{}: {}",
                    pick_for(loc, "已装", "Installed"),
                    inst.join(", ")
                ),
                p.surface_elevated,
                p.text_muted,
            )
            .into_any_element(),
        );
    }
    for (flag, zh, en, bg, fg) in [
        (info.pinned, "已锁定", "Pinned", p.warning_soft, p.warning),
        (
            info.deprecated,
            "已弃用",
            "Deprecated",
            p.warning_soft,
            p.warning,
        ),
        (info.disabled, "已禁用", "Disabled", p.danger_soft, p.danger),
    ] {
        if flag {
            out.push(badge(pick_for(loc, zh, en), bg, fg).into_any_element());
        }
    }
    out
}

fn build_meta_line(info: &BrewPackageInfo, loc: Locale) -> String {
    let tap = info
        .tap
        .as_deref()
        .map(|t| sanitize_terminal_text(t.trim()))
        .filter(|s| !s.is_empty());
    let lic = info
        .license
        .as_deref()
        .map(|l| sanitize_terminal_text(l.trim()))
        .filter(|s| !s.is_empty());
    let mut parts = Vec::new();
    if let Some(t) = tap {
        parts.push(format!("Tap: {t}"));
    }
    if let Some(l) = lic {
        parts.push(format!("{}: {l}", pick_for(loc, "许可证", "License")));
    }
    parts.join("  ·  ")
}

fn build_deps_row(deps: &[String], p: Palette, loc: Locale) -> AnyElement {
    let extra = deps.len().saturating_sub(MAX_DISPLAY_DEPS);
    let preview = deps
        .iter()
        .take(MAX_DISPLAY_DEPS)
        .map(|d| badge(sanitize_terminal_text(d), p.surface_elevated, p.text_muted));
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
        .children(preview)
        .when(extra > 0, |row| {
            let more = match loc {
                Locale::ZhHans => format!("+{extra} 项"),
                Locale::En => format!("+{extra} more"),
            };
            row.child(badge(more, p.surface_elevated, p.text_subtle))
        })
        .into_any_element()
}

impl AppCycleView {
    pub(super) fn trigger_brew_toggle_pin(
        &mut self,
        name: String,
        currently_pinned: bool,
        cx: &mut Context<Self>,
    ) {
        if self.roadmap.brew_hub.busy_msg.is_some() {
            self.set_toast(i18n::toast_task_busy(current_locale()), cx);
            return;
        }
        let loc = current_locale();
        self.roadmap.brew_hub.busy_msg = Some(match (loc, currently_pinned) {
            (Locale::ZhHans, true) => format!("正在解除 {name} 版本锁定…"),
            (Locale::ZhHans, false) => format!("正在锁定 {name} 版本…"),
            (Locale::En, true) => format!("Unpinning {name}…"),
            (Locale::En, false) => format!("Pinning {name}…"),
        });
        cx.notify();

        let pkg_bg = name.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    if currently_pinned {
                        unpin_brew_formula(&pkg_bg)
                    } else {
                        pin_brew_formula(&pkg_bg)
                    }
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.roadmap.brew_hub.busy_msg = None;
                match res {
                    Ok(msg) => {
                        BREW_PIN_INFO_UI.with(|s| {
                            if let Some(info) = s.borrow_mut().inspected_info.as_mut()
                                && !info.is_cask
                                && is_formula_pinned(&info.name, std::slice::from_ref(&name))
                            {
                                info.pinned = !currently_pinned;
                            }
                        });
                        view.push_history(
                            HistoryKind::Config,
                            msg.clone(),
                            i18n::tab_brew_console(loc).into(),
                            None,
                        );
                        view.set_toast(msg, cx);
                        view.refresh_brew_hub(cx);
                    }
                    Err(e) => view.set_toast(format_pin_err(&name, currently_pinned, &e, loc), cx),
                }
            });
        })
        .detach();
    }

    pub(super) fn trigger_brew_inspect_info(
        &mut self,
        name: String,
        is_cask: bool,
        cx: &mut Context<Self>,
    ) {
        BREW_PIN_INFO_UI.with(|s| s.borrow_mut().inspecting_pkg = Some(name.clone()));
        cx.notify();

        let pkg_bg = name.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { inspect_brew_package_info(&pkg_bg, is_cask) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                BREW_PIN_INFO_UI.with(|s| {
                    let mut st = s.borrow_mut();
                    if st.inspecting_pkg.as_deref() == Some(name.as_str()) {
                        st.inspecting_pkg = None;
                    }
                    if let Ok(ref info) = res {
                        st.inspected_info = Some(info.clone());
                    }
                });
                match res {
                    Ok(_) => cx.notify(),
                    Err(e) => view.set_toast(
                        match loc {
                            Locale::ZhHans => format!(
                                "读取 {} 包详情失败：{}",
                                sanitize_terminal_text(&name),
                                sanitize_terminal_text(&e)
                            ),
                            Locale::En => format!(
                                "Failed to inspect {} details: {}",
                                sanitize_terminal_text(&name),
                                sanitize_terminal_text(&e)
                            ),
                        },
                        cx,
                    ),
                }
            });
        })
        .detach();
    }

    fn open_brew_homepage(&mut self, url: &str, cx: &mut Context<Self>) {
        let loc = current_locale();
        if !is_safe_homepage_url(url) {
            self.set_toast(
                pick_for(
                    loc,
                    "无效或不安全的主页链接",
                    "Invalid or unsafe homepage URL",
                ),
                cx,
            );
            return;
        }
        let safe_url = sanitize_terminal_text(url);
        let msg = match Command::new("/usr/bin/open").arg(url).spawn() {
            Ok(_) => match loc {
                Locale::ZhHans => format!("已在浏览器打开 {safe_url}"),
                Locale::En => format!("Opened {safe_url} in browser"),
            },
            Err(e) => match loc {
                Locale::ZhHans => format!("打开主页失败：{e}"),
                Locale::En => format!("Failed to open homepage: {e}"),
            },
        };
        self.set_toast(msg, cx);
    }

    pub(super) fn render_brew_pinned_filter_pill(
        &self,
        filter: BrewHubFilter,
        pinned_count: usize,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !matches!(filter, BrewHubFilter::Leaves | BrewHubFilter::AutoDeps) || pinned_count == 0 {
            return None;
        }
        let (p, loc) = (self.p(), current_locale());
        let active = BREW_PIN_INFO_UI.with(|s| s.borrow().pinned_only);
        let label = match loc {
            Locale::ZhHans => format!("仅看已锁定 ({pinned_count})"),
            Locale::En => format!("Pinned Only ({pinned_count})"),
        };
        let (bd, bg, fg, fw) = if active {
            (p.warning, p.warning_soft, p.warning, FontWeight::MEDIUM)
        } else {
            (p.border, p.surface, p.text_muted, FontWeight::NORMAL)
        };
        Some(
            div()
                .id("bh-pinned-only")
                .cursor_pointer()
                .flex_shrink_0()
                .whitespace_nowrap()
                .px(px(10.0))
                .py(px(4.0))
                .rounded_full()
                .border_1()
                .border_color(bd)
                .bg(bg)
                .text_size(px(11.0))
                .font_weight(fw)
                .text_color(fg)
                .on_click(cx.listener(|_this, _, _, cx| {
                    BREW_PIN_INFO_UI.with(|s| {
                        let mut st = s.borrow_mut();
                        st.pinned_only = !st.pinned_only;
                    });
                    cx.notify();
                }))
                .child(label)
                .into_any_element(),
        )
    }

    pub(super) fn render_brew_pkg_pin_badge(
        &self,
        name: &str,
        is_cask: bool,
        pinned: &[String],
    ) -> Option<AnyElement> {
        if is_cask || !is_formula_pinned(name, pinned) {
            return None;
        }
        let (p, loc) = (self.p(), current_locale());
        Some(badge(pick_for(loc, "已锁定", "Pinned"), p.warning_soft, p.warning).into_any_element())
    }

    pub(super) fn render_brew_pkg_extra_buttons(
        &self,
        id_prefix: &'static str,
        idx: usize,
        pkg: &str,
        is_cask: bool,
        pinned: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (p, loc) = (self.p(), current_locale());
        let loading = BREW_PIN_INFO_UI.with(|s| s.borrow().inspecting_pkg.as_deref() == Some(pkg));
        let (pkg_info, pkg_pin) = (pkg.to_string(), pkg.to_string());
        let info_lbl = pick_for(
            loc,
            if loading { "读取中…" } else { "详情" },
            if loading { "Loading…" } else { "Info" },
        );
        let pin_lbl = pick_for(
            loc,
            if pinned { "解锁" } else { "锁定" },
            if pinned { "Unpin" } else { "Pin" },
        );

        hstack(6.0)
            .flex_shrink_0()
            .child(
                pill_btn(format!("{id_prefix}-info-{idx}"), info_lbl, p)
                    .when(loading, |b| {
                        b.bg(p.accent_soft)
                            .border_color(p.accent)
                            .text_color(p.accent_text)
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.trigger_brew_inspect_info(pkg_info.clone(), is_cask, cx)
                    })),
            )
            .when(!is_cask, |d| {
                d.child(
                    pill_btn(format!("{id_prefix}-pin-{idx}"), pin_lbl, p)
                        .when(pinned, |b| {
                            b.bg(p.warning_soft)
                                .border_color(p.warning)
                                .text_color(p.warning)
                        })
                        .hover(move |s| s.border_color(p.warning).text_color(p.text))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.trigger_brew_toggle_pin(pkg_pin.clone(), pinned, cx)
                        })),
                )
            })
            .into_any_element()
    }

    fn close_inspector_btn(&self, id: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let (p, loc) = (self.p(), current_locale());
        pill_btn(id, pick_for(loc, "关闭", "Close"), p)
            .on_click(cx.listener(|_this, _, _, cx| {
                BREW_PIN_INFO_UI.with(|s| {
                    let mut st = s.borrow_mut();
                    st.inspected_info = None;
                    st.inspecting_pkg = None;
                });
                cx.notify();
            }))
            .into_any_element()
    }

    fn render_brew_info_actions(
        &self,
        info: &BrewPackageInfo,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (p, loc) = (self.p(), current_locale());
        let safe_homepage = info
            .homepage
            .as_deref()
            .map(str::trim)
            .filter(|u| is_safe_homepage_url(u))
            .map(str::to_string);
        let info_for_copy = info.clone();

        hstack(6.0)
            .flex_shrink_0()
            .when_some(safe_homepage, |d, url| {
                d.child(
                    pill_btn(
                        "btn-brew-info-homepage",
                        pick_for(loc, "打开主页", "Homepage"),
                        p,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.open_brew_homepage(&url, cx))),
                )
            })
            .child(
                pill_btn(
                    "btn-brew-info-copy",
                    pick_for(loc, "复制详情", "Copy Info"),
                    p,
                )
                .text_color(p.text)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let (loc, name) = (
                        current_locale(),
                        sanitize_terminal_text(&info_for_copy.name),
                    );
                    let res = copy_text_to_clipboard(&format_brew_package_info_markdown(
                        &info_for_copy,
                        loc,
                    ));
                    let msg = match res {
                        Ok(()) => match loc {
                            Locale::ZhHans => format!("已复制 {name} 的包详情到剪贴板（Markdown）"),
                            Locale::En => {
                                format!("Copied Markdown details for {name} to clipboard")
                            }
                        },
                        Err(e) => match loc {
                            Locale::ZhHans => format!("复制 {name} 详情失败：{e}"),
                            Locale::En => format!("Failed to copy details for {name}: {e}"),
                        },
                    };
                    this.set_toast(msg, cx);
                })),
            )
            .child(self.close_inspector_btn("btn-brew-info-close", cx))
            .into_any_element()
    }

    pub(super) fn render_brew_info_inspector_card(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (inspected, inspecting) = BREW_PIN_INFO_UI.with(|s| {
            (
                s.borrow().inspected_info.clone(),
                s.borrow().inspecting_pkg.clone(),
            )
        });
        let (p, loc) = (self.p(), current_locale());

        if let Some(ref loading_pkg) = inspecting
            && inspected.as_ref().is_none_or(|i| i.name != *loading_pkg)
        {
            let clean = sanitize_terminal_text(loading_pkg);
            let msg = match loc {
                Locale::ZhHans => format!("正在读取 {clean} 元数据与 Caveats…"),
                Locale::En => format!("Inspecting {clean} metadata and caveats…"),
            };
            return Some(
                card(p)
                    .flex_shrink_0()
                    .p(px(12.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(txt(12.0, p.text_muted, msg))
                    .child(self.close_inspector_btn("btn-brew-info-loading-close", cx))
                    .into_any_element(),
            );
        }

        let info = inspected?;
        let name_disp = sanitize_terminal_text(&info.name);
        let full_disp = sanitize_terminal_text(&info.full_name);
        let meta_line = build_meta_line(&info, loc);
        let desc_clean = info
            .desc
            .as_deref()
            .map(|d| sanitize_terminal_text(d.trim()))
            .filter(|d| !d.is_empty());
        let caveats_clean = info
            .caveats
            .as_deref()
            .map(|c| {
                c.trim()
                    .lines()
                    .map(sanitize_terminal_text)
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .filter(|c| !c.is_empty());

        Some(
            card(p)
                .flex_shrink_0()
                .p(px(14.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_start()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    txt(14.0, p.text, name_disp.clone())
                                        .font_weight(FontWeight::SEMIBOLD),
                                )
                                .when(!full_disp.is_empty() && full_disp != name_disp, |d| {
                                    d.child(txt(11.0, p.text_subtle, format!("({full_disp})")))
                                })
                                .children(build_info_badges(&info, p, loc)),
                        )
                        .child(self.render_brew_info_actions(&info, cx)),
                )
                .when_some(desc_clean, |d, desc| d.child(txt(12.0, p.text_muted, desc)))
                .when(!meta_line.is_empty(), |d| {
                    d.child(txt(11.0, p.text_subtle, meta_line))
                })
                .when(!info.dependencies.is_empty(), |d| {
                    d.child(build_deps_row(&info.dependencies, p, loc))
                })
                .when_some(caveats_clean, |d, caveats| {
                    d.child(
                        div()
                            .rounded(px(8.0))
                            .bg(p.warning_soft)
                            .border_1()
                            .border_color(p.warning)
                            .p(px(10.0))
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                txt(11.0, p.warning, "Caveats").font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(
                                div()
                                    .id("brew-info-caveats-scroll")
                                    .max_h(px(110.0))
                                    .overflow_y_scroll()
                                    .text_size(px(11.0))
                                    .text_color(p.text)
                                    .child(caveats),
                            ),
                    )
                })
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_safe_homepage_url_allows_http_https_and_rejects_unsafe_schemes() {
        assert!(is_safe_homepage_url("https://nodejs.org/"));
        assert!(is_safe_homepage_url("http://localhost:8080/docs"));
        let bad = [
            "",
            "https://",
            "https:///path",
            "ftp://example.com",
            "javascript:alert(1)",
            "file:///etc/passwd",
            "https://example.com/foo bar",
            "https://example.com/\n",
            "https://example.com/\x07",
        ];
        for url in bad {
            assert!(!is_safe_homepage_url(url), "expected {url:?} rejected");
        }
    }

    #[test]
    fn pinned_filter_helpers_match_short_and_tap_names_and_scope_to_formula_tabs() {
        let pinned = vec!["postgresql@16".to_string(), "bun".to_string()];
        assert!(is_formula_pinned("postgresql@16", &pinned));
        assert!(is_formula_pinned("PostgreSQL@16", &pinned));
        assert!(is_formula_pinned("oven-sh/bun/bun", &pinned));
        assert!(!is_formula_pinned("node", &pinned));
        assert!(is_pinned_filter_applicable(BrewHubFilter::Leaves, &pinned));
        assert!(is_pinned_filter_applicable(
            BrewHubFilter::AutoDeps,
            &pinned
        ));
        assert!(!is_pinned_filter_applicable(BrewHubFilter::Casks, &pinned));
        assert!(!is_pinned_filter_applicable(
            BrewHubFilter::Services,
            &pinned
        ));
        assert!(!is_pinned_filter_applicable(BrewHubFilter::Taps, &pinned));
        assert!(!is_pinned_filter_applicable(BrewHubFilter::Leaves, &[]));

        let leaves = [
            "git".into(),
            "postgresql@16".into(),
            "oven-sh/bun/bun".into(),
        ];
        let refs: Vec<&String> = leaves.iter().collect();
        let filtered = filter_pinned_formulas(&refs, BrewHubFilter::Leaves, true, &pinned);
        assert_eq!(
            filtered.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
            vec!["postgresql@16", "oven-sh/bun/bun"]
        );
        assert_eq!(
            filter_pinned_formulas(&refs, BrewHubFilter::Casks, true, &pinned).len(),
            3
        );
        assert_eq!(
            filter_pinned_formulas(&refs, BrewHubFilter::Leaves, false, &pinned).len(),
            3
        );
    }

    #[test]
    fn pin_error_formatter_sanitizes_and_localizes() {
        let pin_err = format_pin_err("git", false, "boom\x1b[31m", Locale::ZhHans);
        assert!(pin_err.contains("锁定") && !pin_err.contains('\x1b'));
        let unpin_err = format_pin_err("git", true, "denied", Locale::En);
        assert!(unpin_err.contains("unpin") && unpin_err.contains("denied"));
    }
}
