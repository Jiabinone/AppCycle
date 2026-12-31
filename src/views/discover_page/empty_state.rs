use appcycle_core::discover::DiscoverSource;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for, updates as i18n};
use crate::theme::Palette;
use crate::ui::{badge, card};

struct SourceStarterCard {
    source: DiscoverSource,
    badge_text: &'static str,
    title: &'static str,
    desc: &'static str,
}

fn starter_cards(loc: Locale) -> [SourceStarterCard; 4] {
    [
        SourceStarterCard {
            source: DiscoverSource::Cask,
            badge_text: "Cask",
            title: pick_for(loc, "桌面应用精选", "macOS Desktop Apps"),
            desc: pick_for(
                loc,
                "通过 Homebrew Cask 一键安装浏览器、编辑器与效率工具",
                "Install browsers, editors, and productivity tools via Homebrew Cask",
            ),
        },
        SourceStarterCard {
            source: DiscoverSource::Formula,
            badge_text: "Formula",
            title: pick_for(loc, "开发者命令行工具", "Developer CLI Tools"),
            desc: pick_for(
                loc,
                "检索 Homebrew Formula，快速配置终端、运行时与构建链",
                "Browse Homebrew Formulae for runtimes, shells, and build toolchains",
            ),
        },
        SourceStarterCard {
            source: DiscoverSource::GitHub,
            badge_text: "GitHub",
            title: pick_for(loc, "开源独立软件", "Open-Source Releases"),
            desc: pick_for(
                loc,
                "直连 GitHub Releases，发现热门开源 macOS 工具与最新发行版",
                "Explore popular open-source macOS tools straight from GitHub Releases",
            ),
        },
        SourceStarterCard {
            source: DiscoverSource::Custom,
            badge_text: pick_for(loc, "自定义", "Custom"),
            title: pick_for(loc, "私有与自定义源", "Custom Catalog Sources"),
            desc: pick_for(
                loc,
                "接入团队内部软件清单或个人收藏源，统一检索与安装",
                "Connect personal or team software catalogs for unified search and install",
            ),
        },
    ]
}

fn source_colors(source: DiscoverSource, p: Palette) -> (Rgba, Rgba) {
    match source {
        DiscoverSource::Cask => (p.accent_soft, p.accent_text),
        DiscoverSource::Formula => (p.success_soft, p.success),
        DiscoverSource::GitHub => (p.track, p.text),
        DiscoverSource::Custom => (p.warning_soft, p.warning),
        DiscoverSource::All => (p.accent_soft, p.accent_text),
    }
}

impl AppCycleView {
    pub(crate) fn render_discover_empty_state(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let loc = current_locale();
        let query_empty = self.discover_query.trim().is_empty();

        if !query_empty {
            return card(p)
                .bg(p.surface_elevated)
                .border_color(p.border_strong)
                .py(px(36.0))
                .px(px(24.0))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(12.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text)
                        .child(i18n::discover_empty(loc, self.discover_source, false)),
                )
                .child(
                    div()
                        .id("discover-reset-query")
                        .cursor_pointer()
                        .px(px(14.0))
                        .py(px(6.0))
                        .rounded(px(8.0))
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border_strong)
                        .text_size(px(12.0))
                        .text_color(p.text_muted)
                        .hover(|s| s.border_color(p.accent).text_color(p.text))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.discover_query.clear();
                            this.discover_cursor = 0;
                            this.discover_marked_range = None;
                            this.discover_source = DiscoverSource::All;
                            this.trigger_discover_search(cx);
                        }))
                        .child(pick_for(
                            loc,
                            "重置筛选并查看推荐",
                            "Reset Filter & Show Featured",
                        )),
                )
                .into_any_element();
        }

        let hero = card(p)
            .p(px(22.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex_shrink_0()
                            .w(px(42.0))
                            .h(px(42.0))
                            .rounded(px(11.0))
                            .bg(p.accent_soft)
                            .border_1()
                            .border_color(p.accent)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(18.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.accent_text)
                            .child("✦"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(pick_for(
                                        loc,
                                        "从多源目录探索并一键安装 macOS 软件",
                                        "Discover & install macOS apps across curated sources",
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(p.text_muted)
                                    .child(i18n::discover_empty(loc, self.discover_source, true)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("discover-load-featured")
                            .cursor_pointer()
                            .px(px(15.0))
                            .py(px(8.0))
                            .rounded(px(8.0))
                            .bg(p.accent)
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(0xffffff))
                            .hover(|s| s.opacity(0.9))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.trigger_discover_search(cx);
                            }))
                            .child(i18n::btn_load_featured(loc)),
                    )
                    .child(
                        div()
                            .id("discover-empty-custom")
                            .cursor_pointer()
                            .px(px(12.0))
                            .py(px(8.0))
                            .rounded(px(8.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border_strong)
                            .text_size(px(12.0))
                            .text_color(p.text_muted)
                            .hover(|s| s.border_color(p.accent).text_color(p.text))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_custom_source_modal(cx);
                            }))
                            .child(i18n::btn_manage_custom_sources(loc)),
                    ),
            );

        let cards = starter_cards(loc);
        let render_tile = |idx: usize, item: &SourceStarterCard, cx: &mut Context<Self>| {
            let (bg, fg) = source_colors(item.source, p);
            let target = item.source;
            card(p)
                .id(("discover-starter", idx))
                .flex_1()
                .min_w(px(0.0))
                .cursor_pointer()
                .p(px(14.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .hover(|s| s.bg(p.surface_hover).border_color(p.accent))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.discover_source = target;
                    this.trigger_discover_search(cx);
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(badge(item.badge_text, bg, fg))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(p.text_subtle)
                                .child("→"),
                        ),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(item.title),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(p.text_muted)
                        .child(item.desc),
                )
        };

        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(hero)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(2.0))
                    .pt(px(2.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.text_subtle)
                            .child(pick_for(loc, "按来源快速探索", "Quick Explore by Source")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(render_tile(0, &cards[0], cx))
                    .child(render_tile(1, &cards[1], cx)),
            )
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(render_tile(2, &cards[2], cx))
                    .child(render_tile(3, &cards[3], cx)),
            )
            .into_any_element()
    }
}
