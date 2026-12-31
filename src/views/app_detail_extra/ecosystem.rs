use std::cell::RefCell;
use std::collections::HashSet;

use appcycle_core::app_ecosystem::{
    AppEcosystemSnapshot, collect_app_ecosystem, format_app_ecosystem_markdown,
};
use appcycle_core::extensions::{ExtensionItem, ExtensionStateTone};
use appcycle_core::extensions_clean::matches_extension_query;
use appcycle_core::i18n::{Locale, pick_for};
use appcycle_core::process::copy_to_clipboard;
use appcycle_core::security_profile::BtmEntry;
use appcycle_core::startup::{scan_startup_items, toggle_startup_item};
use appcycle_core::{AppEntry, HistoryKind, StartupItem};
use gpui::{
    AnyElement, Context, Div, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::{AppCycleView, NavSection};
use crate::i18n::{current_locale, startup as i18n_startup};
use crate::theme::Palette;
use crate::ui::{badge, toggle_switch};
use crate::views::roadmap_state::StartupSubTab;

#[derive(Default)]
struct EcosystemUiState {
    expanded_keys: HashSet<String>,
    toggling_paths: HashSet<String>,
}

thread_local! {
    static ECOSYSTEM_UI_STATE: RefCell<EcosystemUiState> = RefCell::new(EcosystemUiState::default());
}

fn with_ui_state<R>(f: impl FnOnce(&mut EcosystemUiState) -> R) -> R {
    ECOSYSTEM_UI_STATE.with(|cell| f(&mut cell.borrow_mut()))
}

fn ecosystem_app_key(app: &AppEntry) -> String {
    [app.path.as_str(), app.bundle_id.as_str(), app.name.as_str()]
        .into_iter()
        .find(|s| !s.trim().is_empty())
        .unwrap_or("")
        .to_string()
}

fn is_ecosystem_expanded(key: &str) -> bool {
    with_ui_state(|st| st.expanded_keys.contains(key))
}

fn toggle_ecosystem_expanded(key: &str) -> bool {
    with_ui_state(|st| {
        if !st.expanded_keys.remove(key) {
            st.expanded_keys.insert(key.to_string());
            true
        } else {
            false
        }
    })
}

fn header_badge_labels(loc: Locale, st: usize, ext: usize, btm: usize) -> (String, String, String) {
    match loc {
        Locale::ZhHans => (
            format!("自启动 {st}"),
            format!("扩展 {ext}"),
            format!("BTM {btm}"),
        ),
        Locale::En => (
            format!("Startup {st}"),
            format!("Ext {ext}"),
            format!("BTM {btm}"),
        ),
    }
}

fn btm_status_label(loc: Locale, btm: &BtmEntry) -> (&'static str, bool, bool) {
    if btm.is_zombie {
        (pick_for(loc, "僵尸残留", "Zombie"), true, false)
    } else if btm.is_enabled {
        (pick_for(loc, "已允许", "Allowed"), false, true)
    } else {
        (pick_for(loc, "已禁用", "Disabled"), false, false)
    }
}

fn pick_matching_query<T>(
    app_name: &str,
    bundle_id: &str,
    items: &[T],
    matches: impl Fn(&T, &str) -> bool,
) -> String {
    if items.is_empty() {
        return String::new();
    }
    for cand in [app_name.trim(), bundle_id.trim()] {
        if !cand.is_empty() && items.iter().all(|item| matches(item, cand)) {
            return cand.to_string();
        }
    }
    String::new()
}

fn btm_matches_query(btm: &BtmEntry, query: &str) -> bool {
    let hay = format!(
        "{} {} {} {} {} {}",
        btm.name,
        btm.developer_name,
        btm.host_app.as_deref().unwrap_or(""),
        btm.url_path,
        btm.linked_launchd.as_deref().unwrap_or(""),
        i18n_startup::btm_search_status_tokens(btm.is_enabled),
    )
    .to_lowercase();
    query
        .trim()
        .to_lowercase()
        .split_whitespace()
        .all(|t| hay.contains(t))
}

fn action_btn(
    id: impl Into<ElementId>,
    label: impl Into<String>,
    p: Palette,
) -> gpui::Stateful<Div> {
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

fn eco_row(
    id: (&'static str, usize),
    title: impl Into<String>,
    badges: Vec<Div>,
    sub: String,
    right: Option<AnyElement>,
    p: Palette,
) -> AnyElement {
    let body = div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text)
                        .child(title.into()),
                )
                .children(badges),
        )
        .children((!sub.trim().is_empty()).then(|| {
            div()
                .text_size(px(10.0))
                .text_color(p.text_subtle)
                .child(sub)
        }));

    div()
        .id(id)
        .px(px(9.0))
        .py(px(7.0))
        .rounded(px(7.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(body)
        .children(right)
        .into_any_element()
}

fn eco_section(
    title: &'static str,
    right: AnyElement,
    not_loaded_msg: Option<&'static str>,
    empty_msg: &'static str,
    rows: Vec<AnyElement>,
    p: Palette,
) -> AnyElement {
    let mut sec = div().flex().flex_col().gap(px(6.0)).child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text_muted)
                    .child(title),
            )
            .child(right),
    );
    if let Some(msg) = not_loaded_msg.or_else(|| rows.is_empty().then_some(empty_msg)) {
        sec = sec.child(
            div()
                .text_size(px(11.0))
                .text_color(p.text_subtle)
                .child(msg),
        );
    } else {
        sec = sec.children(rows);
    }
    sec.into_any_element()
}

fn subtab_btn(
    not_loaded: bool,
    loading: bool,
    ids: (&'static str, &'static str),
    labels: (&'static str, &'static str),
    loc: Locale,
    p: Palette,
) -> gpui::Stateful<Div> {
    let lbl = if !not_loaded {
        labels.1
    } else if loading {
        pick_for(loc, "扫描中…", "Scanning…")
    } else {
        labels.0
    };
    action_btn(if not_loaded { ids.0 } else { ids.1 }, lbl, p)
}

impl AppCycleView {
    fn open_startup_subtab(&mut self, tab: StartupSubTab, query: String, cx: &mut Context<Self>) {
        self.nav = NavSection::Startup;
        self.roadmap.startup_tab = tab;
        let field = if tab == StartupSubTab::Extensions {
            self.roadmap.extensions_filter = None;
            &mut self.roadmap.extensions_search
        } else {
            &mut self.roadmap.btm_search
        };
        field.cursor = query.len();
        field.query = query;
        field.marked_range = None;
        if tab == StartupSubTab::Extensions && self.roadmap.extensions.is_empty() {
            self.refresh_extensions(cx);
        } else {
            cx.notify();
        }
    }
    pub(crate) fn copy_app_ecosystem_action(
        &mut self,
        app: &AppEntry,
        eco: &AppEcosystemSnapshot,
        cx: &mut Context<Self>,
    ) {
        let loc = current_locale();
        let md = format_app_ecosystem_markdown(app, eco, loc);
        match copy_to_clipboard(&md) {
            Ok(()) => self.set_toast(
                match loc {
                    Locale::ZhHans => format!("已复制「{}」后台生态清单", app.name),
                    Locale::En => format!("Copied ecosystem checklist for {}", app.name),
                },
                cx,
            ),
            Err(e) => self.set_toast(
                format!("{}: {e}", pick_for(loc, "复制失败", "Copy failed")),
                cx,
            ),
        }
    }

    pub(crate) fn toggle_ecosystem_startup_async(
        &mut self,
        item: StartupItem,
        cx: &mut Context<Self>,
    ) {
        let loc = current_locale();
        if item.protected {
            self.set_toast(
                pick_for(
                    loc,
                    "系统核心服务已受白名单保护",
                    "Protected system service cannot be modified",
                ),
                cx,
            );
            return;
        }
        let path_key = item.path.clone();
        if with_ui_state(|st| !st.toggling_paths.insert(path_key.clone())) {
            return;
        }
        cx.notify();

        let (target_enable, label, path_bg, label_bg) = (
            !item.enabled,
            item.name.clone(),
            item.path.clone(),
            item.name.clone(),
        );
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    toggle_startup_item(&path_bg, &label_bg, target_enable)?;
                    Ok::<Vec<StartupItem>, String>(scan_startup_items())
                })
                .await;
            with_ui_state(|st| {
                st.toggling_paths.remove(&path_key);
            });
            let _ = this.update(cx, |view, cx| {
                let cur_loc = current_locale();
                match res {
                    Ok(fresh) => {
                        if !fresh.is_empty() {
                            view.startup_items = fresh;
                        } else if let Some(slot) = view
                            .startup_items
                            .iter_mut()
                            .find(|s| s.path == item.path && s.name == label)
                        {
                            slot.enabled = target_enable;
                        }
                        view.push_history(
                            HistoryKind::Config,
                            i18n_startup::startup_toggle_history_title(
                                cur_loc,
                                target_enable,
                                &label,
                            ),
                            i18n_startup::startup_toggle_history_detail(cur_loc, &item.path),
                            None,
                        );
                        view.set_toast(
                            i18n_startup::startup_toggle_toast(cur_loc, target_enable, &label),
                            cx,
                        );
                    }
                    Err(e) => view.set_toast(e, cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn render_app_ecosystem_card(
        &self,
        app: &AppEntry,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (p, loc, key) = (self.p(), current_locale(), ecosystem_app_key(app));
        let expanded = is_ecosystem_expanded(&key);
        let eco = collect_app_ecosystem(
            app,
            &self.startup_items,
            &self.roadmap.extensions,
            &self.roadmap.btm_entries,
        );

        let (st_n, ext_n, btm_n) = (
            eco.startup_items.len(),
            eco.extensions.len(),
            eco.btm_entries.len(),
        );
        let (st_lbl, ext_lbl, btm_lbl) = header_badge_labels(loc, st_n, ext_n, btm_n);
        let badge_c = |active: bool, warn: bool| {
            if warn {
                (p.warning_soft, p.warning)
            } else if active {
                (p.accent_soft, p.accent_text)
            } else {
                (p.surface, p.text_subtle)
            }
        };
        let (st_bg, st_fg) = badge_c(eco.enabled_startup_count() > 0 || st_n > 0, false);
        let (ext_bg, ext_fg) = badge_c(ext_n > 0, false);
        let (btm_bg, btm_fg) = badge_c(btm_n > 0, eco.zombie_btm_count() > 0);

        let (key_toggle, app_copy, eco_copy) = (key, app.clone(), eco.clone());
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .id("eco-card-toggle-header")
                    .flex_1()
                    .min_w(px(0.0))
                    .cursor_pointer()
                    .py(px(2.0))
                    .rounded(px(6.0))
                    .hover(|s| s.bg(p.surface_hover))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        toggle_ecosystem_expanded(&key_toggle);
                        cx.notify();
                    }))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.text_subtle)
                            .child(if expanded { "▾" } else { "▸" }),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(pick_for(loc, "关联后台生态", "Linked Ecosystem")),
                    )
                    .child(badge(st_lbl, st_bg, st_fg))
                    .child(badge(ext_lbl, ext_bg, ext_fg))
                    .child(badge(btm_lbl, btm_bg, btm_fg)),
            )
            .child(
                action_btn(
                    "btn-copy-app-ecosystem",
                    pick_for(loc, "复制生态清单", "Copy Ecosystem"),
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.copy_app_ecosystem_action(&app_copy, &eco_copy, cx);
                })),
            );

        let card = div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .p(px(12.0))
            .rounded(px(10.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border)
            .child(header);

        if !expanded {
            return card;
        }
        card.child(self.render_eco_startup_section(&eco.startup_items, p, loc, cx))
            .child(self.render_eco_extensions_section(app, &eco.extensions, p, loc, cx))
            .child(self.render_eco_btm_section(app, &eco.btm_entries, p, loc, cx))
    }

    fn render_eco_startup_section(
        &self,
        items: &[StartupItem],
        p: Palette,
        loc: Locale,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let count_lbl = format!("{} {}", items.len(), pick_for(loc, "项", "items"));
        let rows: Vec<AnyElement> = items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let toggling = with_ui_state(|st| st.toggling_paths.contains(&item.path));
                let item_clone = item.clone();
                let title = item.display_name();
                let (st_lbl, st_bg, st_fg) = if item.enabled {
                    (
                        pick_for(loc, "已启用", "Enabled"),
                        p.success_soft,
                        p.success,
                    )
                } else {
                    (
                        pick_for(loc, "已禁用", "Disabled"),
                        p.surface_elevated,
                        p.text_subtle,
                    )
                };
                let mut badges = vec![
                    badge(item.scope.label_for(loc), p.surface_elevated, p.text_muted),
                    badge(st_lbl, st_bg, st_fg),
                ];
                if item.missing_binary {
                    badges.push(badge(
                        pick_for(loc, "缺失目标", "Missing"),
                        p.warning_soft,
                        p.warning,
                    ));
                }
                let sub = if title != item.name {
                    format!("{} · {}", item.name, item.path)
                } else {
                    item.path.clone()
                };
                let toggle = div()
                    .id(("eco-startup-toggle", i))
                    .flex_shrink_0()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_ecosystem_startup_async(item_clone.clone(), cx)
                    }))
                    .child(toggle_switch(item.enabled, item.protected || toggling, p))
                    .into_any_element();
                eco_row(("eco-startup-row", i), title, badges, sub, Some(toggle), p)
            })
            .collect();
        eco_section(
            pick_for(loc, "开机自启动 (launchd)", "Launchd Startup Items"),
            div()
                .text_size(px(10.0))
                .text_color(p.text_subtle)
                .child(count_lbl)
                .into_any_element(),
            None,
            pick_for(loc, "暂无关联 launchd 自启动项", "No linked launchd items"),
            rows,
            p,
        )
    }

    fn render_eco_extensions_section(
        &self,
        app: &AppEntry,
        items: &[ExtensionItem],
        p: Palette,
        loc: Locale,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (not_loaded, app_name, app_bid, items_nav) = (
            self.roadmap.extensions.is_empty(),
            app.name.clone(),
            app.bundle_id.clone(),
            items.to_vec(),
        );
        let btn = subtab_btn(
            not_loaded,
            self.roadmap.extensions_loading,
            ("btn-eco-scan-extensions", "btn-eco-open-extensions"),
            (
                pick_for(loc, "扫描扩展", "Scan Extensions"),
                pick_for(loc, "前往扩展页", "Open Extensions"),
            ),
            loc,
            p,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            if not_loaded {
                this.refresh_extensions(cx);
            } else {
                let q =
                    pick_matching_query(&app_name, &app_bid, &items_nav, matches_extension_query);
                this.open_startup_subtab(StartupSubTab::Extensions, q, cx);
            }
        }));
        let rows = items
            .iter()
            .enumerate()
            .map(|(i, ext)| {
                let (state_label, tone) = ext.state_display_for(loc);
                let (st_bg, st_fg) = match tone {
                    ExtensionStateTone::Active => (p.success_soft, p.success),
                    ExtensionStateTone::Enabled => (p.accent_soft, p.accent_text),
                    ExtensionStateTone::Neutral => (p.surface, p.text_muted),
                    ExtensionStateTone::Disabled => (p.track, p.text_subtle),
                };
                let sub = ext
                    .path
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map_or_else(
                        || ext.identifier.clone(),
                        |path| format!("{} · {}", ext.identifier, path),
                    );
                let badges = vec![
                    badge(ext.kind.label_for(loc), p.surface_elevated, p.text_muted),
                    badge(state_label, st_bg, st_fg),
                ];
                eco_row(("eco-ext-row", i), ext.name.clone(), badges, sub, None, p)
            })
            .collect();
        eco_section(
            pick_for(loc, "系统扩展", "System Extensions"),
            btn.into_any_element(),
            not_loaded.then(|| pick_for(loc, "扩展未扫描，点击右侧按需加载", "Not scanned yet")),
            pick_for(loc, "暂无关联系统或宿主扩展", "No linked extensions"),
            rows,
            p,
        )
    }

    fn render_eco_btm_section(
        &self,
        app: &AppEntry,
        items: &[BtmEntry],
        p: Palette,
        loc: Locale,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (not_loaded, app_name, app_bid, items_nav) = (
            !self.roadmap.btm_scanned_once,
            app.name.clone(),
            app.bundle_id.clone(),
            items.to_vec(),
        );
        let btn = subtab_btn(
            not_loaded,
            self.roadmap.btm_loading,
            ("btn-eco-scan-btm", "btn-eco-open-btm"),
            (
                pick_for(loc, "扫描 BTM", "Scan BTM"),
                pick_for(loc, "前往 BTM", "Open BTM"),
            ),
            loc,
            p,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            if not_loaded {
                this.refresh_btm_entries(cx);
            } else {
                let q = pick_matching_query(&app_name, &app_bid, &items_nav, btm_matches_query);
                this.open_startup_subtab(StartupSubTab::Btm, q, cx);
            }
        }));
        let rows = items
            .iter()
            .enumerate()
            .map(|(i, btm)| {
                let (st_label, is_zombie, is_enabled) = btm_status_label(loc, btm);
                let (st_bg, st_fg) = if is_zombie {
                    (p.danger_soft, p.danger)
                } else if is_enabled {
                    (p.success_soft, p.success)
                } else {
                    (p.surface_elevated, p.text_subtle)
                };
                let sub = match (
                    btm.linked_launchd.as_deref().filter(|s| !s.is_empty()),
                    !btm.url_path.trim().is_empty(),
                ) {
                    (Some(lbl), true) => format!("launchd: {lbl} · {}", btm.url_path),
                    (Some(lbl), false) => format!("launchd: {lbl}"),
                    (None, true) => btm.url_path.clone(),
                    (None, false) => btm.disposition.clone(),
                };
                let badges = vec![
                    badge(
                        btm.item_type_label_for(loc),
                        p.surface_elevated,
                        p.text_muted,
                    ),
                    badge(st_label, st_bg, st_fg),
                ];
                eco_row(("eco-btm-row", i), btm.name.clone(), badges, sub, None, p)
            })
            .collect();
        eco_section(
            pick_for(loc, "后台任务 (BTM)", "Background Tasks (BTM)"),
            btn.into_any_element(),
            not_loaded.then(|| pick_for(loc, "BTM 未扫描，点击右侧按需检查", "Not scanned yet")),
            pick_for(loc, "暂无关联 BTM 后台任务", "No linked BTM tasks"),
            rows,
            p,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::extensions::ExtensionKind;

    fn mk_btm(
        name: &str,
        host_app: Option<&str>,
        url_path: &str,
        is_enabled: bool,
        is_zombie: bool,
    ) -> BtmEntry {
        BtmEntry {
            name: name.into(),
            developer_name: String::new(),
            team_id: String::new(),
            item_type: "background tasks (0x2000)".into(),
            disposition: String::new(),
            url_path: url_path.into(),
            is_enabled,
            is_zombie,
            linked_launchd: None,
            host_app: host_app.map(str::to_string),
            host_bundle_id: None,
            linked_startup_path: None,
            linked_startup_enabled: None,
            path_exists: !is_zombie,
            icon_png_path: None,
        }
    }

    #[test]
    fn ecosystem_toggle_state_persists_per_app_key() {
        let key = "/Applications/EcosystemUnitTest.app";
        assert!(!is_ecosystem_expanded(key));
        assert!(toggle_ecosystem_expanded(key));
        assert!(is_ecosystem_expanded(key));
        assert!(!toggle_ecosystem_expanded(key));
        assert!(!is_ecosystem_expanded(key));
    }

    #[test]
    fn header_badges_and_btm_status_labels_are_bilingual() {
        assert_eq!(
            header_badge_labels(Locale::ZhHans, 2, 3, 1),
            ("自启动 2".into(), "扩展 3".into(), "BTM 1".into())
        );
        assert_eq!(
            header_badge_labels(Locale::En, 2, 3, 1),
            ("Startup 2".into(), "Ext 3".into(), "BTM 1".into())
        );
        assert_eq!(
            btm_status_label(Locale::ZhHans, &mk_btm("H", None, "", false, true)),
            ("僵尸残留", true, false)
        );
        assert_eq!(
            btm_status_label(Locale::En, &mk_btm("H", None, "", true, false)),
            ("Allowed", false, true)
        );
        assert_eq!(
            btm_status_label(Locale::En, &mk_btm("H", None, "", false, false)),
            ("Disabled", false, false)
        );
    }

    #[test]
    fn nav_search_query_picks_only_when_all_matched_items_remain_visible() {
        let ext = ExtensionItem {
            id: 1,
            kind: ExtensionKind::SystemExtension,
            name: "Docker Networking".into(),
            identifier: "com.docker.docker.vmnet".into(),
            version: "1.0".into(),
            state: "enabled".into(),
            host_app: Some("Docker".into()),
            host_bundle_id: Some("com.docker.docker".into()),
            path: None,
            icon_png_path: None,
            orphan_residual: false,
        };
        assert_eq!(
            pick_matching_query(
                "Docker Desktop",
                "com.docker.docker",
                &[ext],
                matches_extension_query
            ),
            "com.docker.docker"
        );
        let btm = mk_btm(
            "Docker Helper",
            Some("Docker Desktop"),
            "/Applications/Docker.app/Contents/MacOS/Docker",
            true,
            false,
        );
        assert_eq!(
            pick_matching_query(
                "Docker Desktop",
                "com.docker.docker",
                &[btm],
                btm_matches_query
            ),
            "Docker Desktop"
        );
    }
}
