use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, pick_for, updates as i18n};
use crate::ui::{badge, card};

impl AppCycleView {
    /// 未安装 `mas` CLI 时在「软件更新」页展示的可选增强引导横幅。
    pub(crate) fn render_mas_guide_banner(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let loc = current_locale();
        let has_brew = self.is_brew_installed();
        let installing = self.installing_mas;

        card(p)
            .p(px(14.0))
            .bg(p.surface_elevated)
            .border_color(p.border_strong)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .min_w(px(0.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(pick_for(
                                        loc,
                                        "增强 Mac App Store 更新能力（推荐安装 mas）",
                                        "Enhance Mac App Store Updates (Install mas)",
                                    )),
                            )
                            .child(badge(
                                pick_for(loc, "可选 CLI", "Optional CLI"),
                                p.accent_soft,
                                p.accent_text,
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(p.text_muted)
                            .child(pick_for(
                                loc,
                                "当前使用免登录公开目录接口（覆盖独立 Mac 应用）；安装 mas 后可补齐 iOS/Mac 通用购买应用检测与一键升级",
                                "Currently using the public catalog API for standalone Mac apps. Install mas for universal purchase detection and one-click upgrades.",
                            )),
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
                            .id("mas-guide-recheck-btn")
                            .cursor_pointer()
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(8.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .text_size(px(11.5))
                            .text_color(p.text_muted)
                            .hover(|s| s.bg(p.surface_hover))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.recheck_mas_status(cx);
                            }))
                            .child(pick_for(loc, "重新检测", "Recheck")),
                    )
                    .child(
                        div()
                            .id("mas-guide-install-btn")
                            .px(px(12.0))
                            .py(px(6.0))
                            .rounded(px(8.0))
                            .bg(if installing { p.accent_soft } else { p.accent })
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if installing {
                                p.accent_text
                            } else {
                                rgb(0xffffff)
                            })
                            .when(!installing, |d| d.cursor_pointer().hover(|s| s.opacity(0.92)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.trigger_install_mas(cx);
                            }))
                            .child(i18n::btn_mas_action(loc, installing, has_brew)),
                    ),
            )
            .into_any_element()
    }

    /// 「软件更新 → 开发工具链」分栏顶部的生态纳管概览与一键启用卡片。
    pub(crate) fn render_toolchain_overview_banner(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let loc = current_locale();
        if !self.settings.check_toolchain_updates {
            return card(p)
                .p(px(14.0))
                .bg(p.surface_elevated)
                .border_color(p.border_strong)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .min_w(px(0.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(pick_for(
                                            loc,
                                            "多语言开发工具链更新检测尚未开启",
                                            "Dev Toolchain Update Checks Disabled",
                                        )),
                                )
                                .child(badge(
                                    pick_for(loc, "未启用", "Disabled"),
                                    p.warning_soft,
                                    p.warning,
                                )),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(p.text_muted)
                                .child(pick_for(
                                    loc,
                                    "开启后自动扫描 Rustup · Cargo · Node/npm · NVM · pnpm · Bun · uv · pipx · Go (~/go/bin) · gh 扩展",
                                    "Scans Rustup · Cargo · Node/npm · NVM · pnpm · Bun · uv · pipx · Go (~/go/bin) · gh extensions",
                                )),
                        ),
                )
                .child(
                    div()
                        .id("toolchain-enable-now-btn")
                        .cursor_pointer()
                        .flex_shrink_0()
                        .px(px(13.0))
                        .py(px(7.0))
                        .rounded(px(8.0))
                        .bg(p.accent)
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(0xffffff))
                        .hover(|s| s.opacity(0.92))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.settings.check_toolchain_updates = true;
                            this.save_settings(cx);
                            this.trigger_manual_update_check(cx);
                        }))
                        .child(pick_for(loc, "一键开启并立即检测", "Enable & Check Now")),
                )
                .into_any_element();
        }

        let inv = &self.toolchain_inventory;
        let eco_count = inv.ecosystems.len();
        let pkg_total = inv.total_packages;

        card(p)
            .p(px(14.0))
            .bg(p.surface_elevated)
            .border_color(p.border)
            .flex()
            .flex_col()
            .gap(px(9.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(i18n::toolchain_overview_title(
                                        loc, eco_count, pkg_total,
                                    )),
                            )
                            .child(badge(
                                pick_for(loc, "多源直读", "Multi-Source"),
                                p.success_soft,
                                p.success,
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.text_subtle)
                            .child("crates.io · npmjs · PyPI · proxy.golang.org · GitHub"),
                    ),
            )
            .when(!inv.ecosystems.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .children(inv.ecosystems.iter().map(|(eco, cnt)| {
                            badge(format!("{} · {}", eco, cnt), p.track, p.text_muted)
                        })),
                )
            })
            .into_any_element()
    }
}
