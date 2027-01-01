use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use appcycle_core::discover::CustomSourceEntry;
use appcycle_core::discover::custom_health::{
    CustomSourceHealth, CustomSourceHealthResult, audit_custom_sources_health,
    fetch_github_release_prefill, parse_github_repo_input,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::ui::badge;

#[derive(Default)]
struct HealthUiState {
    generation: u64,
    results: HashMap<usize, CustomSourceHealthResult>,
}

thread_local! {
    static HEALTH_STATE: RefCell<HealthUiState> = RefCell::new(HealthUiState::default());
    static HEALTH_AUDITING: Cell<bool> = const { Cell::new(false) };
    static GITHUB_PREFILLING: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn clear_custom_health_cache() {
    HEALTH_STATE.with(|state| {
        let mut s = state.borrow_mut();
        s.generation = s.generation.wrapping_add(1);
        s.results.clear();
    });
    HEALTH_AUDITING.with(|flag| flag.set(false));
    GITHUB_PREFILLING.with(|flag| flag.set(false));
}

fn current_generation() -> u64 {
    HEALTH_STATE.with(|state| state.borrow().generation)
}

fn is_health_auditing() -> bool {
    HEALTH_AUDITING.with(|flag| flag.get())
}

fn is_github_prefilling() -> bool {
    GITHUB_PREFILLING.with(|flag| flag.get())
}

fn normalized_url(entry: &CustomSourceEntry) -> Option<String> {
    entry
        .url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn cached_health_for_entry(idx: usize, entry: &CustomSourceEntry) -> Option<CustomSourceHealth> {
    let want_url = normalized_url(entry);
    HEALTH_STATE.with(|state| {
        let s = state.borrow();
        let res = s.results.get(&idx)?;
        (res.name == entry.name && res.url == want_url).then(|| res.health.clone())
    })
}

fn summarize_cached_health(entries: &[CustomSourceEntry]) -> Option<(usize, usize)> {
    let mut matched = 0usize;
    let mut healthy = 0usize;
    let mut broken = 0usize;
    for (idx, entry) in entries.iter().enumerate() {
        if let Some(health) = cached_health_for_entry(idx, entry) {
            matched += 1;
            match health {
                CustomSourceHealth::Healthy { .. } => healthy += 1,
                CustomSourceHealth::Broken { .. } | CustomSourceHealth::InvalidUrl => broken += 1,
                CustomSourceHealth::CaskOnly => {}
            }
        }
    }
    (matched > 0).then_some((healthy, broken))
}

fn health_summary(
    loc: Locale,
    count: usize,
    offline: bool,
    results: Option<(usize, usize)>,
) -> String {
    let total = match loc {
        Locale::ZhHans => format!("共 {count} 条"),
        Locale::En if count == 1 => "1 source".to_string(),
        Locale::En => format!("{count} sources"),
    };
    if offline && count > 0 {
        let note = pick_for(loc, "离线时暂停检测", "Link checks paused offline");
        format!("{total} · {note}")
    } else if let Some((ok, bad)) = results {
        match loc {
            Locale::ZhHans => format!("{total} · {ok} 正常，{bad} 异常"),
            Locale::En => format!("{total} · {ok} healthy, {bad} broken"),
        }
    } else {
        total
    }
}

impl AppCycleView {
    pub(crate) fn trigger_github_prefill_for_form(&mut self, cx: &mut Context<Self>) {
        if is_github_prefilling() {
            return;
        }
        let raw_url = self
            .custom_source_modal
            .as_ref()
            .and_then(|m| m.form.as_ref())
            .map(|f| f.url.trim().to_string())
            .unwrap_or_default();

        if parse_github_repo_input(&raw_url).is_none() {
            self.set_toast(
                pick_for(
                    current_locale(),
                    "请先在链接栏输入 owner/repo 或 GitHub 仓库地址",
                    "Enter owner/repo or a GitHub URL in the URL field first",
                ),
                cx,
            );
            return;
        }

        let gen_id = current_generation();
        GITHUB_PREFILLING.with(|flag| flag.set(true));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move { fetch_github_release_prefill(&raw_url) })
                .await;

            let _ = this.update(cx, |view, cx| {
                if current_generation() != gen_id {
                    return;
                }
                GITHUB_PREFILLING.with(|flag| flag.set(false));

                let loc = current_locale();
                let Some(form) = view
                    .custom_source_modal
                    .as_mut()
                    .and_then(|m| m.form.as_mut())
                else {
                    cx.notify();
                    return;
                };

                match outcome {
                    Ok(prefill) => {
                        form.name = prefill.name;
                        if !prefill.desc.is_empty() {
                            form.desc = prefill.desc;
                        }
                        form.version = prefill.version.clone();
                        form.url = prefill.download_url;
                        form.cursor = form.active_text().len();
                        form.marked_range = None;
                        view.clear_text_selection();

                        let msg = match prefill.asset_name {
                            Some(asset) => match loc {
                                appcycle_core::i18n::Locale::ZhHans => {
                                    format!(
                                        "已识别 GitHub Release v{}（{}）",
                                        prefill.version, asset
                                    )
                                }
                                appcycle_core::i18n::Locale::En => {
                                    format!(
                                        "Auto-filled GitHub Release v{} ({})",
                                        prefill.version, asset
                                    )
                                }
                            },
                            None => match loc {
                                appcycle_core::i18n::Locale::ZhHans => format!(
                                    "已识别 v{}，未匹配安装包，已填入 Releases 链接",
                                    prefill.version
                                ),
                                appcycle_core::i18n::Locale::En => format!(
                                    "Found v{}; no macOS installer matched, filled Releases URL",
                                    prefill.version
                                ),
                            },
                        };
                        view.set_toast(msg, cx);
                        cx.notify();
                    }
                    Err(err) => {
                        view.set_toast(err, cx);
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    pub(crate) fn trigger_audit_custom_sources_health(&mut self, cx: &mut Context<Self>) {
        if self.settings.offline_mode || is_health_auditing() {
            return;
        }
        let entries = self
            .custom_source_modal
            .as_ref()
            .map(|m| m.entries.clone())
            .unwrap_or_default();
        if entries.is_empty() {
            self.set_toast(
                pick_for(
                    current_locale(),
                    "暂无可检测的自定义源条目",
                    "No custom source entries to check",
                ),
                cx,
            );
            return;
        }

        let gen_id = current_generation();
        HEALTH_AUDITING.with(|flag| flag.set(true));
        cx.notify();

        cx.spawn(async move |this, cx| {
            let results = cx
                .background_executor()
                .spawn(async move { audit_custom_sources_health(&entries) })
                .await;

            let _ = this.update(cx, |view, cx| {
                if current_generation() != gen_id {
                    return;
                }
                HEALTH_AUDITING.with(|flag| flag.set(false));
                if view.settings.offline_mode {
                    clear_custom_health_cache();
                    cx.notify();
                    return;
                }

                let mut healthy = 0usize;
                let mut broken = 0usize;
                HEALTH_STATE.with(|state| {
                    let mut s = state.borrow_mut();
                    s.results.clear();
                    for item in results {
                        match item.health {
                            CustomSourceHealth::Healthy { .. } => healthy += 1,
                            CustomSourceHealth::Broken { .. } | CustomSourceHealth::InvalidUrl => {
                                broken += 1
                            }
                            CustomSourceHealth::CaskOnly => {}
                        }
                        s.results.insert(item.index, item);
                    }
                });

                let loc = current_locale();
                let msg = match loc {
                    appcycle_core::i18n::Locale::ZhHans => {
                        format!("链接巡检完成：{} 正常，{} 异常", healthy, broken)
                    }
                    appcycle_core::i18n::Locale::En => {
                        format!(
                            "Link check complete: {} healthy, {} broken",
                            healthy, broken
                        )
                    }
                };
                view.set_toast(msg, cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_custom_list_health_bar(
        &self,
        entries: &[CustomSourceEntry],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let offline = self.settings.offline_mode;
        let auditing = !offline && is_health_auditing();
        let disabled = offline || auditing || entries.is_empty();
        let status_text = if auditing {
            pick_for(loc, "正在检测下载链接…", "Checking links…").to_string()
        } else {
            let results = if offline {
                None
            } else {
                summarize_cached_health(entries)
            };
            health_summary(loc, entries.len(), offline, results)
        };

        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .px(px(2.0))
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(p.text_muted)
                    .child(status_text),
            )
            .child(
                div()
                    .id("cs-check-links-btn")
                    .when(!disabled, |d| {
                        d.cursor_pointer()
                            .hover(|s| s.border_color(p.accent).text_color(p.text))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.trigger_audit_custom_sources_health(cx);
                            }))
                    })
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded(px(7.0))
                    .bg(p.surface_elevated)
                    .border_1()
                    .border_color(if auditing { p.accent } else { p.border_strong })
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if disabled {
                        p.text_subtle
                    } else {
                        p.text_muted
                    })
                    .child(if auditing {
                        pick_for(loc, "检测中…", "Checking…")
                    } else {
                        pick_for(loc, "检测链接", "Check Links")
                    }),
            )
    }

    pub(crate) fn render_custom_entry_health_badge(
        &self,
        idx: usize,
        entry: &CustomSourceEntry,
    ) -> Option<AnyElement> {
        if self.settings.offline_mode {
            return None;
        }
        let health = cached_health_for_entry(idx, entry)?;
        let p = self.p();
        let loc = current_locale();
        let elem = match health {
            CustomSourceHealth::Healthy { status } => {
                badge(format!("OK {}", status), p.success_soft, p.success)
            }
            CustomSourceHealth::Broken { status, .. } => {
                let label = match status {
                    Some(code) => match loc {
                        appcycle_core::i18n::Locale::ZhHans => format!("失效 {}", code),
                        appcycle_core::i18n::Locale::En => format!("Broken {}", code),
                    },
                    None => pick_for(loc, "失效", "Broken").to_string(),
                };
                badge(label, p.danger_soft, p.danger)
            }
            CustomSourceHealth::CaskOnly => badge(
                pick_for(loc, "仅 Cask", "Cask Only"),
                p.track,
                p.text_subtle,
            ),
            CustomSourceHealth::InvalidUrl => badge(
                pick_for(loc, "非 HTTPS", "Non-HTTPS"),
                p.warning_soft,
                p.warning,
            ),
        };
        Some(elem.into_any_element())
    }

    pub(crate) fn render_custom_copy_url_btn(
        &self,
        idx: usize,
        entry: &CustomSourceEntry,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let url = normalized_url(entry)?;
        let p = self.p();
        let loc = current_locale();
        Some(
            div()
                .id(("cs-copy-url", idx))
                .cursor_pointer()
                .px(px(9.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
                .text_size(px(11.0))
                .text_color(p.text_muted)
                .hover(|s| s.border_color(p.accent).text_color(p.text))
                .on_click(cx.listener(move |this, _, _, cx| {
                    Self::write_clipboard_text(&url, cx);
                    this.set_toast(
                        pick_for(current_locale(), "已复制直链地址", "Copied URL"),
                        cx,
                    );
                }))
                .child(pick_for(loc, "复制直链", "Copy URL"))
                .into_any_element(),
        )
    }

    pub(crate) fn render_github_autofill_btn(
        &self,
        url_input: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let loading = is_github_prefilling();
        let matched = parse_github_repo_input(url_input).is_some();

        div()
            .id("cs-github-autofill")
            .when(!loading, |d| {
                d.cursor_pointer()
                    .hover(|s| s.opacity(0.85))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.trigger_github_prefill_for_form(cx);
                    }))
            })
            .px(px(7.0))
            .py(px(2.0))
            .rounded(px(5.0))
            .bg(if matched && !loading {
                p.accent_soft
            } else {
                p.surface_elevated
            })
            .border_1()
            .border_color(if matched && !loading {
                p.accent
            } else {
                p.border
            })
            .text_size(px(10.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if loading {
                p.text_subtle
            } else if matched {
                p.accent_text
            } else {
                p.text_muted
            })
            .child(if loading {
                pick_for(loc, "识别中…", "Fetching…")
            } else {
                pick_for(loc, "识别 GitHub Release", "Auto-fill GitHub")
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_summary_distinguishes_offline_from_broken_links() {
        let offline = health_summary(Locale::En, 1, true, Some((0, 1)));
        assert_eq!(offline, "1 source · Link checks paused offline");
        assert!(health_summary(Locale::ZhHans, 1, true, None).contains("离线"));
        assert_eq!(health_summary(Locale::En, 0, false, None), "0 sources");
        assert_eq!(health_summary(Locale::En, 1, false, None), "1 source");
        let checked = health_summary(Locale::En, 2, false, Some((1, 1)));
        assert_eq!(checked, "2 sources · 1 healthy, 1 broken");
    }

    fn mk_entry(name: &str, url: Option<&str>, cask: Option<&str>) -> CustomSourceEntry {
        CustomSourceEntry {
            name: name.into(),
            desc: String::new(),
            version: "1.0.0".into(),
            url: url.map(str::to_string),
            cask: cask.map(str::to_string),
        }
    }

    #[test]
    fn custom_source_health_cache_matches_entry_identity_and_clears() {
        clear_custom_health_cache();
        let e0 = mk_entry(
            "AppCycle",
            Some("https://github.com/Jiabinone/AppCycle"),
            None,
        );
        let e1 = mk_entry("BrokenApp", Some("https://example.com/missing.dmg"), None);
        let e2 = mk_entry("Ghostty", None, Some("ghostty"));

        HEALTH_STATE.with(|state| {
            let mut s = state.borrow_mut();
            s.results.insert(
                0,
                CustomSourceHealthResult {
                    index: 0,
                    name: "AppCycle".into(),
                    url: Some("https://github.com/Jiabinone/AppCycle".into()),
                    health: CustomSourceHealth::Healthy { status: 200 },
                },
            );
            s.results.insert(
                1,
                CustomSourceHealthResult {
                    index: 1,
                    name: "BrokenApp".into(),
                    url: Some("https://example.com/missing.dmg".into()),
                    health: CustomSourceHealth::Broken {
                        status: Some(404),
                        reason: "HTTP 404".into(),
                    },
                },
            );
            s.results.insert(
                2,
                CustomSourceHealthResult {
                    index: 2,
                    name: "Ghostty".into(),
                    url: None,
                    health: CustomSourceHealth::CaskOnly,
                },
            );
        });

        assert_eq!(
            cached_health_for_entry(0, &e0),
            Some(CustomSourceHealth::Healthy { status: 200 })
        );
        assert_eq!(summarize_cached_health(&[e0.clone(), e1, e2]), Some((1, 1)));

        // URL 或名称变更后不能误命中旧缓存
        let modified = mk_entry("AppCycle", Some("https://example.com/other.dmg"), None);
        assert_eq!(cached_health_for_entry(0, &modified), None);

        let before_gen = current_generation();
        clear_custom_health_cache();
        assert_ne!(current_generation(), before_gen);
        assert_eq!(cached_health_for_entry(0, &e0), None);
    }
}
