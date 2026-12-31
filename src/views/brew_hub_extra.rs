use appcycle_core::HistoryKind;
use appcycle_core::brew_manage::{
    BrewInventory, export_brewfile_to_downloads, format_brewfile_from_inventory,
    inspect_brew_reverse_deps, is_protected_core_tap, untap_brew_repo,
};
use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::fs_utils::shorten_home;
use appcycle_core::i18n::Locale;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{brew as i18n, current_locale, pick_for};
use crate::ui::{badge, card};
use crate::views::roadmap_state::{BrewHubFilter, PendingRoadmapConfirm};

impl AppCycleView {
    pub(crate) fn trigger_brew_untap(&mut self, tap: String, cx: &mut Context<Self>) {
        if self.roadmap.brew_hub.busy_msg.is_some() {
            return;
        }
        self.roadmap.brew_hub.busy_msg = Some(i18n::busy_untap(current_locale(), &tap));
        self.roadmap.console_open = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { untap_brew_repo(&tap) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.roadmap.brew_hub.busy_msg = None;
                match res {
                    Ok(msg) => {
                        view.push_history(
                            HistoryKind::Config,
                            msg.clone(),
                            i18n::tab_brew_console(loc).into(),
                            None,
                        );
                        view.set_toast(msg, cx);
                        view.refresh_brew_hub(cx);
                    }
                    Err(e) => view.set_toast(i18n::toast_untap_failed(loc, &e), cx),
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
        let loc = current_locale();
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
                                badge(
                                    pick_for(loc, "官方核心 Tap", "Core Tap"),
                                    p.surface_elevated,
                                    p.text_muted,
                                )
                            } else {
                                badge(
                                    pick_for(loc, "第三方 Tap", "3rd-Party Tap"),
                                    p.warning_soft,
                                    p.warning,
                                )
                            })
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(p.text)
                                    .child(tap_str.clone()),
                            ),
                    )
                    .child(if protected {
                        badge(
                            pick_for(loc, "受保护", "Protected"),
                            p.surface_elevated,
                            p.text_subtle,
                        )
                        .into_any_element()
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
                                    this.set_toast(i18n::toast_task_busy(current_locale()), cx);
                                    return;
                                }
                                this.roadmap.pending_confirm =
                                    Some(PendingRoadmapConfirm::BrewUntap {
                                        tap: tap_str.clone(),
                                    });
                                cx.notify();
                            }))
                            .child(pick_for(loc, "移出", "Untap"))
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
        let loc = current_locale();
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
                    .child(i18n::hub_empty_msg(loc, kw)),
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
                                    .child(i18n::btn_jump_group(loc, label, cnt))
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
                        .child(pick_for(loc, "清空搜索条件", "Clear Search")),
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
        self.set_toast(
            pick_for(
                current_locale(),
                "正在重新检测本机 Homebrew…",
                "Rechecking local Homebrew…",
            ),
            cx,
        );
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { appcycle_core::homebrew::find_brew().is_some() })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.roadmap.brew_hub.brew_available = Some(found);
                if found {
                    view.set_toast(
                        pick_for(
                            loc,
                            "已检测到 Homebrew，CLI 工具与控制台已解锁！",
                            "Homebrew detected — CLI tools and Hub unlocked",
                        ),
                        cx,
                    );
                    view.refresh_brew_hub(cx);
                    view.trigger_discover_search(cx);
                } else {
                    view.set_toast(
                        pick_for(
                            loc,
                            "仍未检测到 Homebrew（请确认终端安装已完成并已写入 /opt/homebrew/bin/brew）",
                            "Homebrew still not found (ensure installation finished at /opt/homebrew/bin/brew)",
                        ),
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
        let loc = current_locale();
        if appcycle_core::process::copy_to_clipboard(Self::HOMEBREW_INSTALL_CMD).is_ok() {
            let msg = if from_cli_item {
                pick_for(
                    loc,
                    "CLI 工具依赖 Homebrew：已复制官方安装命令，请在「终端」粘贴回车安装后点击「重新检测」",
                    "CLI tools require Homebrew. Install command copied — run it in Terminal, then click Recheck",
                )
            } else {
                pick_for(
                    loc,
                    "已复制 Homebrew 官方安装命令，请在「终端」粘贴回车安装，完成后点击「重新检测」",
                    "Homebrew install command copied — run it in Terminal, then click Recheck",
                )
            };
            self.set_toast(msg, cx);
        } else {
            self.set_toast(
                pick_for(
                    loc,
                    "复制命令失败，请点击「官网 brew.sh ↗」查看安装方式",
                    "Copy failed. Open brew.sh ↗ for installation instructions",
                ),
                cx,
            );
        }
    }

    /// 未检测到 Homebrew 时的统一友好引导卡片（复用于「发现软件 → CLI 工具」与「Homebrew 控制台」）。
    pub(crate) fn render_missing_brew_banner(
        &self,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        let loc = current_locale();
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
                                    .child(pick_for(
                                        loc,
                                        "未检测到 Homebrew，CLI 工具安装暂不可用",
                                        "Homebrew Not Detected — CLI Installs Unavailable",
                                    )),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .child(if compact {
                                        pick_for(
                                            loc,
                                            "命令行工具依赖 Homebrew 包管理器；桌面 Cask / GitHub 软件仍可直接点安装走官网直链下载。",
                                            "CLI tools require Homebrew. Desktop Casks and GitHub apps can still be installed via direct download.",
                                        )
                                    } else {
                                        pick_for(
                                            loc,
                                            "未在 /opt/homebrew/bin/brew 或 /usr/local/bin/brew 检测到 Homebrew。安装后即可使用 CLI 工具一键安装、孤儿依赖清理、服务管理与软件接管。",
                                            "Homebrew was not found at /opt/homebrew/bin/brew or /usr/local/bin/brew. Install it to enable CLI installs, orphan cleanup, services, and app adoption.",
                                        )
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
                            .child(pick_for(loc, "复制官方安装命令", "Copy Install Command")),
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
                            .child(pick_for(loc, "官网 brew.sh ↗", "brew.sh ↗")),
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
                            .child(pick_for(loc, "重新检测", "Recheck")),
                    ),
            )
            .into_any_element()
    }

    /// CLI 工具搜索命中较少时，提示切换「全部」以覆盖属于 Cask 的 CLI 包（如 codex）。
    pub(crate) fn render_formula_cask_hint(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        let loc = current_locale();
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
                    .child(pick_for(
                        loc,
                        "部分命令行工具（如 codex）在 Homebrew 中属于 Cask 包，切换到「全部」可同时搜索 4 个来源。",
                        "Some CLI tools (e.g. codex) are packaged as Homebrew Casks. Switch to \"All\" to search all 4 sources.",
                    )),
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
                    .child(pick_for(loc, "切换至全部", "Switch to All")),
            )
            .into_any_element()
    }

    pub(crate) fn render_brewfile_export_actions(
        &self,
        inv: &BrewInventory,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        let loc = current_locale();
        let inv_copy = inv.clone();
        let inv_export = inv.clone();
        div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .id("btn-brew-copy-brewfile")
                    .flex_shrink_0()
                    .cursor_pointer()
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(8.0))
                    .bg(p.surface_elevated)
                    .border_1()
                    .border_color(p.border)
                    .text_size(px(11.0))
                    .text_color(p.text_muted)
                    .hover(|s| s.border_color(p.accent).text_color(p.text))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let loc = current_locale();
                        let content = format_brewfile_from_inventory(&inv_copy);
                        match copy_text_to_clipboard(&content) {
                            Ok(()) => this.set_toast(
                                pick_for(
                                    loc,
                                    "已复制 Brewfile 到剪贴板（可直接用于 brew bundle）",
                                    "Copied Brewfile to clipboard (ready for brew bundle)",
                                ),
                                cx,
                            ),
                            Err(e) => this.set_toast(
                                match loc {
                                    Locale::ZhHans => format!("复制 Brewfile 失败：{}", e),
                                    Locale::En => format!("Failed to copy Brewfile: {}", e),
                                },
                                cx,
                            ),
                        }
                    }))
                    .child(pick_for(loc, "复制 Brewfile", "Copy Brewfile")),
            )
            .child(
                div()
                    .id("btn-brew-export-brewfile")
                    .flex_shrink_0()
                    .cursor_pointer()
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(8.0))
                    .bg(p.surface_elevated)
                    .border_1()
                    .border_color(p.border)
                    .text_size(px(11.0))
                    .text_color(p.text)
                    .hover(|s| s.border_color(p.accent))
                    .on_click(cx.listener(move |_this, _, _, cx| {
                        let inv_bg = inv_export.clone();
                        cx.spawn(async move |this, cx| {
                            let res = cx
                                .background_executor()
                                .spawn(async move { export_brewfile_to_downloads(&inv_bg) })
                                .await;
                            let _ = this.update(cx, |view, cx| {
                                let loc = current_locale();
                                match res {
                                    Ok(path) => {
                                        let disp = shorten_home(&path);
                                        view.push_history(
                                            HistoryKind::Config,
                                            pick_for(
                                                loc,
                                                "导出 Homebrew Brewfile",
                                                "Exported Homebrew Brewfile",
                                            )
                                            .into(),
                                            disp.clone(),
                                            None,
                                        );
                                        view.set_toast(
                                            match loc {
                                                Locale::ZhHans => {
                                                    format!("已导出 Brewfile 至 {}", disp)
                                                }
                                                Locale::En => {
                                                    format!("Exported Brewfile to {}", disp)
                                                }
                                            },
                                            cx,
                                        );
                                    }
                                    Err(e) => view.set_toast(
                                        match loc {
                                            Locale::ZhHans => {
                                                format!("导出 Brewfile 失败：{}", e)
                                            }
                                            Locale::En => {
                                                format!("Failed to export Brewfile: {}", e)
                                            }
                                        },
                                        cx,
                                    ),
                                }
                            });
                        })
                        .detach();
                    }))
                    .child(pick_for(loc, "导出 Brewfile", "Export Brewfile")),
            )
            .into_any_element()
    }

    pub(crate) fn trigger_inspect_brew_uses(&mut self, pkg: String, cx: &mut Context<Self>) {
        if self.roadmap.brew_hub.busy_msg.is_some() {
            self.set_toast(i18n::toast_task_busy(current_locale()), cx);
            return;
        }
        let loc = current_locale();
        self.roadmap.brew_hub.busy_msg = Some(match loc {
            Locale::ZhHans => format!("正在反查 {} 的反向依赖…", pkg),
            Locale::En => format!("Checking installed dependents of {}…", pkg),
        });
        cx.notify();

        let pkg_bg = pkg.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { inspect_brew_reverse_deps(&pkg_bg) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.roadmap.brew_hub.busy_msg = None;
                let msg = match res {
                    Ok(deps) if deps.is_empty() => match loc {
                        Locale::ZhHans => {
                            format!("没有其他已安装包依赖 {}，可安全卸载", pkg)
                        }
                        Locale::En => {
                            format!("No installed packages depend on {} — safe to uninstall", pkg)
                        }
                    },
                    Ok(deps) if deps.len() <= 6 => {
                        let sep = if loc == Locale::ZhHans { "、" } else { ", " };
                        let list = deps.join(sep);
                        match loc {
                            Locale::ZhHans => {
                                format!("{} 被 {} 个已安装包依赖：{}", pkg, deps.len(), list)
                            }
                            Locale::En => format!(
                                "{} is used by {} installed package(s): {}",
                                pkg,
                                deps.len(),
                                list
                            ),
                        }
                    }
                    Ok(deps) => {
                        let sep = if loc == Locale::ZhHans { "、" } else { ", " };
                        let preview = deps.iter().take(6).cloned().collect::<Vec<_>>().join(sep);
                        match loc {
                            Locale::ZhHans => format!(
                                "{} 被 {} 个已安装包依赖（前 6 项）：{} 等（完整清单已写入 Brew 控制台日志）",
                                pkg,
                                deps.len(),
                                preview
                            ),
                            Locale::En => format!(
                                "{} is used by {} installed packages (first 6): {}, … (full list logged in Brew Console)",
                                pkg,
                                deps.len(),
                                preview
                            ),
                        }
                    }
                    Err(e) => match loc {
                        Locale::ZhHans => format!("反查 {} 依赖失败：{}", pkg, e),
                        Locale::En => format!("Failed to inspect dependents for {}: {}", pkg, e),
                    },
                };
                view.set_toast(msg, cx);
            });
        })
        .detach();
    }

    pub(crate) fn render_brew_uses_button(
        &self,
        id_prefix: &'static str,
        idx: usize,
        pkg: &str,
        is_cask: bool,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if is_cask {
            return None;
        }
        let p = self.p();
        let loc = current_locale();
        let pkg_c = pkg.to_string();
        Some(
            div()
                .id((id_prefix, idx))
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
                .hover(|s| s.border_color(p.accent).text_color(p.text))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.trigger_inspect_brew_uses(pkg_c.clone(), cx);
                }))
                .child(pick_for(loc, "反查依赖", "Used By"))
                .into_any_element(),
        )
    }
}
