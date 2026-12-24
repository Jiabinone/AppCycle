use appcycle_core::HistoryKind;
use appcycle_core::brew_manage::{is_protected_core_tap, untap_brew_repo};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::ui::{badge, card};
use crate::views::roadmap_state::{BrewHubFilter, PendingRoadmapConfirm};

impl AppCycleView {
    pub(crate) fn trigger_brew_untap(&mut self, tap: String, cx: &mut Context<Self>) {
        if self.roadmap.brew_hub.busy_msg.is_some() {
            return;
        }
        self.roadmap.brew_hub.busy_msg = Some(format!("正在移出 Tap {}…", tap));
        self.roadmap.console_open = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { untap_brew_repo(&tap) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.brew_hub.busy_msg = None;
                match res {
                    Ok(msg) => {
                        view.push_history(
                            HistoryKind::Config,
                            msg.clone(),
                            "Homebrew 控制台".into(),
                            None,
                        );
                        view.set_toast(msg, cx);
                        view.refresh_brew_hub(cx);
                    }
                    Err(e) => view.set_toast(format!("移出 Tap 失败：{}", e), cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn render_brew_taps_rows(
        &self,
        taps: &[&String],
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let p = self.p();
        taps.iter()
            .enumerate()
            .map(|(i, tap)| {
                let tap_str = (*tap).clone();
                let protected = is_protected_core_tap(&tap_str);
                div()
                    .id(("brew-tap", i))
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
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(if protected {
                                badge("官方核心 Tap", p.surface_elevated, p.text_muted)
                            } else {
                                badge("第三方 Tap", p.warning_soft, p.warning)
                            })
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(p.text)
                                    .child(tap_str.clone()),
                            ),
                    )
                    .child(if protected {
                        badge("受保护", p.surface_elevated, p.text_subtle).into_any_element()
                    } else {
                        div()
                            .id(("brew-tap-rm", i))
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(6.0))
                            .bg(p.danger_soft)
                            .text_size(px(11.0))
                            .text_color(p.danger)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.roadmap.brew_hub.busy_msg.is_some() {
                                    this.set_toast("已有 Homebrew 任务正在执行，请稍候", cx);
                                    return;
                                }
                                this.roadmap.pending_confirm =
                                    Some(PendingRoadmapConfirm::BrewUntap {
                                        tap: tap_str.clone(),
                                    });
                                cx.notify();
                            }))
                            .child("移出")
                            .into_any_element()
                    })
                    .into_any_element()
            })
            .collect()
    }

    pub(crate) fn render_brew_hub_empty_state(
        &self,
        kw: &str,
        other_hits: Vec<(BrewHubFilter, &'static str, usize)>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        let has_kw = !kw.is_empty();
        card(p)
            .flex_shrink_0()
            .p(px(24.0))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(p.text_muted)
                    .child(if has_kw {
                        format!("当前分组未找到包含「{}」的条目", kw)
                    } else {
                        "当前分组暂无条目".into()
                    }),
            )
            .when(!other_hits.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_center()
                        .gap(px(8.0))
                        .children(other_hits.into_iter().enumerate().map(
                            |(i, (f, label, cnt))| {
                                div()
                                    .id(("brew-hub-jump", i))
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(7.0))
                                    .bg(p.accent_soft)
                                    .border_1()
                                    .border_color(p.accent)
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.accent_text)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.roadmap.brew_hub.filter = f;
                                        cx.notify();
                                    }))
                                    .child(format!("去「{}」查看 ({})", label, cnt))
                            },
                        )),
                )
            })
            .when(has_kw, |d| {
                d.child(
                    div()
                        .id("btn-brew-hub-empty-clear")
                        .cursor_pointer()
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded(px(6.0))
                        .bg(p.surface_elevated)
                        .border_1()
                        .border_color(p.border)
                        .text_size(px(11.0))
                        .text_color(p.text_muted)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.roadmap.brew_hub.search.clear();
                            window.notify_text_input_changed(&this.focus_handle);
                            cx.notify();
                        }))
                        .child("清空搜索条件"),
                )
            })
            .into_any_element()
    }

    /// 官方标准 Homebrew 安装命令（仅复制到剪贴板交由用户知情后在终端执行，绝不后台静默跑远端脚本）。
    pub(crate) const HOMEBREW_INSTALL_CMD: &'static str = r#"/bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)""#;

    /// 零子进程快速探测本机是否已安装 Homebrew（优先读取缓存状态，避免 render 每帧 fork）。
    pub(crate) fn is_brew_installed(&self) -> bool {
        if let Some(avail) = self.roadmap.brew_hub.brew_available {
            return avail;
        }
        std::path::Path::new("/opt/homebrew/bin/brew").is_file()
            || std::path::Path::new("/usr/local/bin/brew").is_file()
    }

    /// 后台重新检测本机 Homebrew 安装状态；若已安装则自动刷新发现目录与 Homebrew 控制台。
    pub(crate) fn recheck_homebrew_status(&mut self, cx: &mut Context<Self>) {
        self.set_toast("正在重新检测本机 Homebrew…", cx);
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { appcycle_core::homebrew::find_brew().is_some() })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.brew_hub.brew_available = Some(found);
                if found {
                    view.set_toast("已检测到 Homebrew，CLI 工具与控制台已解锁！", cx);
                    view.refresh_brew_hub(cx);
                    view.trigger_discover_search(cx);
                } else {
                    view.set_toast(
                        "仍未检测到 Homebrew（请确认终端安装已完成并已写入 /opt/homebrew/bin/brew）",
                        cx,
                    );
                }
            });
        })
        .detach();
    }

    /// 复制 Homebrew 官方安装命令并给出清晰操作指引。
    pub(crate) fn copy_homebrew_install_cmd(
        &mut self,
        from_cli_item: bool,
        cx: &mut Context<Self>,
    ) {
        if appcycle_core::process::copy_to_clipboard(Self::HOMEBREW_INSTALL_CMD).is_ok() {
            let msg = if from_cli_item {
                "CLI 工具依赖 Homebrew：已复制官方安装命令，请在「终端」粘贴回车安装后点击「重新检测」"
            } else {
                "已复制 Homebrew 官方安装命令，请在「终端」粘贴回车安装，完成后点击「重新检测」"
            };
            self.set_toast(msg, cx);
        } else {
            self.set_toast("复制命令失败，请点击「官网 brew.sh ↗」查看安装方式", cx);
        }
    }

    /// 未检测到 Homebrew 时的统一友好引导卡片（复用于「发现软件 → CLI 工具」与「Homebrew 控制台」）。
    pub(crate) fn render_missing_brew_banner(
        &self,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        div()
            .p(px(if compact { 12.0 } else { 20.0 }))
            .rounded(px(11.0))
            .bg(p.warning_soft)
            .border_1()
            .border_color(p.warning)
            .flex()
            .flex_col()
            .gap(px(if compact { 8.0 } else { 12.0 }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_size(px(if compact { 12.0 } else { 14.0 }))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.warning)
                                    .child("未检测到 Homebrew，CLI 工具安装暂不可用"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .child(if compact {
                                        "命令行工具依赖 Homebrew 包管理器；桌面 Cask / GitHub 软件仍可直接点安装走官网直链下载。"
                                    } else {
                                        "未在 /opt/homebrew/bin/brew 或 /usr/local/bin/brew 检测到 Homebrew。安装后即可使用 CLI 工具一键安装、孤儿依赖清理、服务管理与软件接管。"
                                    }),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id(if compact {
                                "brew-guide-copy-compact"
                            } else {
                                "brew-guide-copy-full"
                            })
                            .cursor_pointer()
                            .px(px(11.0))
                            .py(px(5.0))
                            .rounded(px(7.0))
                            .bg(p.accent)
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(gpui::rgb(0xffffff))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.copy_homebrew_install_cmd(false, cx);
                            }))
                            .child("复制官方安装命令"),
                    )
                    .child(
                        div()
                            .id(if compact {
                                "brew-guide-web-compact"
                            } else {
                                "brew-guide-web-full"
                            })
                            .cursor_pointer()
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(7.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border_strong)
                            .text_size(px(11.0))
                            .text_color(p.text)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Err(e) =
                                    appcycle_core::update_verify::open_https_url("https://brew.sh")
                                {
                                    this.set_toast(e, cx);
                                }
                            }))
                            .child("官网 brew.sh ↗"),
                    )
                    .child(
                        div()
                            .id(if compact {
                                "brew-guide-recheck-compact"
                            } else {
                                "brew-guide-recheck-full"
                            })
                            .cursor_pointer()
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(7.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .hover(|s| s.border_color(p.accent).text_color(p.text))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.recheck_homebrew_status(cx);
                            }))
                            .child("重新检测"),
                    ),
            )
            .into_any_element()
    }

    /// CLI 工具搜索命中较少时，提示切换「全部」以覆盖属于 Cask 的 CLI 包（如 codex）。
    pub(crate) fn render_formula_cask_hint(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        div()
            .px(px(12.0))
            .py(px(8.0))
            .rounded(px(9.0))
            .bg(p.accent_soft)
            .border_1()
            .border_color(p.accent)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(p.accent_text)
                    .child("部分命令行工具（如 codex）在 Homebrew 中属于 Cask 包，切换到「全部」可同时搜索 4 个来源。"),
            )
            .child(
                div()
                    .id("discover-switch-all")
                    .flex_shrink_0()
                    .cursor_pointer()
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded(px(6.0))
                    .bg(p.accent)
                    .text_size(px(11.0))
                    .text_color(gpui::rgb(0xffffff))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.discover_source = appcycle_core::discover::DiscoverSource::All;
                        this.trigger_discover_search(cx);
                    }))
                    .child("切换至全部"),
            )
            .into_any_element()
    }
}
