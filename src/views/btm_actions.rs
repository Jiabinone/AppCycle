use std::collections::BTreeMap;
use std::path::PathBuf;

use appcycle_core::HistoryKind;
use appcycle_core::admin_session::{admin_session_remaining_secs, session_reset_btm};
use appcycle_core::security_profile::{BtmEntry, scan_btm_entries_via_session};
use appcycle_core::startup::{remove_startup_item, scan_startup_items, toggle_startup_item};
use gpui::Context;

use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, pick_for, startup as i18n};

pub(crate) struct BtmGroup {
    pub(crate) key: String,
    pub(crate) title: String,
    pub(crate) host_app_id: Option<usize>,
    pub(crate) host_icon: Option<PathBuf>,
    pub(crate) fallback_text: String,
    pub(crate) fallback_color: u32,
    pub(crate) allowed_count: usize,
    pub(crate) zombie_count: usize,
    pub(crate) items: Vec<BtmEntry>,
}

pub(crate) fn btm_fallback_icon(name: &str, is_zombie: bool, is_enabled: bool) -> (String, u32) {
    let color = if is_zombie {
        0xdc2626
    } else if is_enabled {
        0x059669
    } else {
        0x475569
    };
    let mut chars = name
        .chars()
        .filter(|c| c.is_alphanumeric() || !c.is_ascii());
    let text = match (chars.next(), chars.next()) {
        (Some(a), Some(b)) if a.is_ascii() && b.is_ascii() => {
            format!("{}{}", a.to_ascii_uppercase(), b.to_ascii_uppercase())
        }
        (Some(a), _) => a.to_uppercase().to_string(),
        _ => "BT".into(),
    };
    (text, color)
}

impl AppCycleView {
    pub(crate) fn execute_btm_toggle_launchd(
        &mut self,
        path: String,
        label: String,
        enable: bool,
        cx: &mut Context<Self>,
    ) {
        if self.roadmap.btm_busy {
            return;
        }
        let apps = self.apps.clone();
        self.roadmap.btm_busy = true;
        cx.notify();

        let path_bg = path.clone();
        let label_bg = label.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    toggle_startup_item(&path_bg, &label_bg, enable)?;
                    let fresh_startups = scan_startup_items();
                    // 仅在 5 分钟管理员会话活跃时自动重扫 BTM，避免操作用户级 Agent 后强弹密码框或吞掉成功结果
                    let fresh_btm = if admin_session_remaining_secs().is_some() {
                        scan_btm_entries_via_session(&apps, &fresh_startups).ok()
                    } else {
                        None
                    };
                    Ok::<(Vec<appcycle_core::StartupItem>, Option<Vec<BtmEntry>>), String>((
                        fresh_startups,
                        fresh_btm,
                    ))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.btm_busy = false;
                match res {
                    Ok((fresh_startups, fresh_btm_opt)) => {
                        let loc = current_locale();
                        view.startup_items = fresh_startups;
                        let synced = fresh_btm_opt.is_some();
                        if let Some(fresh_btm) = fresh_btm_opt {
                            view.roadmap.btm_entries = fresh_btm;
                            view.roadmap.btm_scanned_once = true;
                        } else {
                            for item in &mut view.roadmap.btm_entries {
                                if item.linked_startup_path.as_deref() == Some(path.as_str()) {
                                    item.linked_startup_enabled = Some(enable);
                                }
                            }
                        }
                        view.set_toast(i18n::btm_toast_toggled(loc, enable, &label, synced), cx);
                        view.push_history(
                            HistoryKind::Config,
                            i18n::btm_history_toggle_title(loc, enable, &label),
                            i18n::btm_history_toggle_detail(loc, &path),
                            None,
                        );
                    }
                    Err(e) => view.set_toast(e, cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn execute_btm_remove_launchd(
        &mut self,
        name: String,
        path: String,
        label: String,
        cx: &mut Context<Self>,
    ) {
        if self.roadmap.btm_busy {
            return;
        }
        let use_trash = self.settings.use_trash;
        let apps = self.apps.clone();
        self.roadmap.btm_busy = true;
        cx.notify();

        let path_bg = path.clone();
        let label_bg = label.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    remove_startup_item(&path_bg, &label_bg, use_trash)?;
                    let fresh_startups = scan_startup_items();
                    let fresh_btm = if admin_session_remaining_secs().is_some() {
                        scan_btm_entries_via_session(&apps, &fresh_startups).ok()
                    } else {
                        None
                    };
                    Ok::<(Vec<appcycle_core::StartupItem>, Option<Vec<BtmEntry>>), String>((
                        fresh_startups,
                        fresh_btm,
                    ))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.btm_busy = false;
                match res {
                    Ok((fresh_startups, fresh_btm_opt)) => {
                        let loc = current_locale();
                        view.startup_items = fresh_startups;
                        let synced = fresh_btm_opt.is_some();
                        if let Some(fresh_btm) = fresh_btm_opt {
                            view.roadmap.btm_entries = fresh_btm;
                            view.roadmap.btm_scanned_once = true;
                        } else {
                            for item in &mut view.roadmap.btm_entries {
                                if item.linked_startup_path.as_deref() == Some(path.as_str()) {
                                    item.linked_startup_path = None;
                                    item.linked_launchd = None;
                                    item.linked_startup_enabled = None;
                                }
                            }
                        }
                        view.set_toast(i18n::btm_toast_removed(loc, &name, synced), cx);
                        view.push_history(
                            HistoryKind::Clean,
                            i18n::btm_history_remove_title(loc, &name),
                            i18n::btm_history_remove_detail(loc, &path),
                            None,
                        );
                    }
                    Err(e) => view.set_toast(e, cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn execute_btm_reset(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.btm_busy {
            return;
        }
        let apps = self.apps.clone();
        self.roadmap.btm_busy = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    session_reset_btm()?;
                    let fresh_startups = scan_startup_items();
                    let fresh_btm_res = scan_btm_entries_via_session(&apps, &fresh_startups);
                    Ok::<
                        (
                            Vec<appcycle_core::StartupItem>,
                            Result<Vec<BtmEntry>, String>,
                        ),
                        String,
                    >((fresh_startups, fresh_btm_res))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.btm_busy = false;
                match res {
                    Ok((fresh_startups, fresh_btm_res)) => {
                        let loc = current_locale();
                        view.startup_items = fresh_startups;
                        view.push_history(
                            HistoryKind::Clean,
                            pick_for(
                                loc,
                                "重置 macOS BTM 后台许可数据库",
                                "Reset macOS BTM Database",
                            )
                            .into(),
                            pick_for(
                                loc,
                                "已执行 sfltool resetbtm 清理幽灵残留记录",
                                "Ran sfltool resetbtm to clear ghost background entries",
                            )
                            .into(),
                            None,
                        );
                        match fresh_btm_res {
                            Ok(fresh) => {
                                view.roadmap.btm_entries = fresh;
                                view.roadmap.btm_scanned_once = true;
                                view.set_toast(
                                    pick_for(
                                        loc,
                                        "已重置 BTM 数据库（建议稍后重启 Mac 使登录项完全重建）",
                                        "BTM database reset (restart your Mac to fully rebuild login items)",
                                    ),
                                    cx,
                                );
                            }
                            Err(err) => {
                                view.set_toast(i18n::btm_toast_reset_rescan_err(loc, &err), cx);
                            }
                        }
                    }
                    Err(e) => view.set_toast(e, cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn find_btm_host_app(&self, e: &BtmEntry) -> Option<(usize, Option<PathBuf>)> {
        if let Some(ref bid) = e.host_bundle_id
            && let Some(app) = self
                .apps
                .iter()
                .find(|a| a.bundle_id.eq_ignore_ascii_case(bid))
        {
            return Some((app.id, app.icon_png_path.clone()));
        }
        if let Some(ref host_name) = e.host_app
            && let Some(app) = self
                .apps
                .iter()
                .find(|a| a.name.eq_ignore_ascii_case(host_name))
        {
            return Some((app.id, app.icon_png_path.clone()));
        }
        None
    }

    pub(crate) fn build_btm_groups(&self, items: &[BtmEntry]) -> Vec<BtmGroup> {
        let mut map: BTreeMap<String, Vec<BtmEntry>> = BTreeMap::new();
        for item in items {
            let key = item
                .host_app
                .clone()
                .filter(|s| !s.trim().is_empty())
                .or_else(|| {
                    let dev = item.developer_name.trim();
                    if !dev.is_empty() {
                        Some(dev.to_string())
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| "__other__".into());
            map.entry(key).or_default().push(item.clone());
        }

        let mut groups: Vec<BtmGroup> = map
            .into_iter()
            .map(|(key, group_items)| {
                let is_other = key == "__other__";
                let title = if is_other {
                    pick_for(
                        current_locale(),
                        "其他与未归属后台项",
                        "Other & Unassigned Items",
                    )
                    .into()
                } else {
                    key.clone()
                };
                let host_info = group_items.iter().find_map(|e| self.find_btm_host_app(e));
                let host_app_id = host_info.as_ref().map(|(id, _)| *id);
                let host_icon = host_info
                    .and_then(|(_, icon)| icon)
                    .or_else(|| group_items.iter().find_map(|e| e.icon_png_path.clone()));
                let allowed_count = group_items.iter().filter(|e| e.is_enabled).count();
                let zombie_count = group_items.iter().filter(|e| e.is_zombie).count();
                let (fallback_text, fallback_color) =
                    btm_fallback_icon(&title, zombie_count > 0, allowed_count > 0);
                BtmGroup {
                    key,
                    title,
                    host_app_id,
                    host_icon,
                    fallback_text,
                    fallback_color,
                    allowed_count,
                    zombie_count,
                    items: group_items,
                }
            })
            .collect();

        groups.sort_by(|a, b| {
            let a_other = a.key == "__other__";
            let b_other = b.key == "__other__";
            b.zombie_count
                .cmp(&a.zombie_count)
                .then_with(|| a_other.cmp(&b_other))
                .then_with(|| (b.allowed_count > 0).cmp(&(a.allowed_count > 0)))
                .then_with(|| b.items.len().cmp(&a.items.len()))
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
        groups
    }
}
