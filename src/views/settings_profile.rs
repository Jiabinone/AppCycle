use std::path::PathBuf;

use appcycle_core::autostart::set_login_autostart;
use appcycle_core::discover::{pick_export_json_with_prompt, pick_import_json_with_prompt};
use appcycle_core::fs_utils::{compact_local_timestamp_now, shorten_home};
use appcycle_core::settings::profile::{
    SETTINGS_PROFILE_SCHEMA_VERSION, SettingsProfileImportResult, export_settings_profile_to_path,
    import_settings_profile_from_path,
};
use appcycle_core::trash::reveal_in_finder;
use appcycle_core::{AppSettings, HistoryKind};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::theme::ThemeMode;
use crate::ui::{badge, card};

fn import_prompt(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "选择要导入的 AppCycle 配置备份（JSON）",
        "Choose an AppCycle settings backup (JSON) to import",
    )
}

fn export_prompt(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "保存 AppCycle 配置备份（JSON）",
        "Save an AppCycle settings backup (JSON)",
    )
}

fn profile_summary_text(ignored_count: usize, purge_count: usize, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("{ignored_count} 条忽略规则 · {purge_count} 个自选目录"),
        Locale::En => format!("Ignore rules {ignored_count} · Custom folders {purge_count}"),
    }
}

fn export_success_toast(short_path: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("已导出配置档案至 {short_path}"),
        Locale::En => format!("Exported settings profile to {short_path}"),
    }
}

fn import_success_toast(result: &SettingsProfileImportResult, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!(
            "已导入配置档案（{} 条忽略规则 · {} 个代码目录）",
            result.ignored_rules_count, result.purge_roots_count
        ),
        Locale::En => format!(
            "Imported settings profile ({} ignore rules · {} purge roots)",
            result.ignored_rules_count, result.purge_roots_count
        ),
    }
}

fn reveal_success_toast(short_path: &str, loc: Locale) -> String {
    match loc {
        Locale::ZhHans => format!("已在 Finder 中定位 {short_path}"),
        Locale::En => format!("Revealed {short_path} in Finder"),
    }
}

impl AppCycleView {
    pub(crate) fn render_settings_profile_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let loc = current_locale();
        let p = self.p();
        let ignored_count = self.settings.ignored_count();
        let purge_count = self.settings.purge_roots.len();

        card(p)
            .p(px(16.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.text)
                                    .child(pick_for(
                                        loc,
                                        "AppCycle 配置备份",
                                        "AppCycle Settings Backup",
                                    )),
                            )
                            .child(badge(
                                format!("JSON v{SETTINGS_PROFILE_SCHEMA_VERSION}"),
                                p.track,
                                p.text_subtle,
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .child(pick_for(
                                loc,
                                "包含扫描、清理和快捷键设置",
                                "Includes scan, cleanup, and shortcut settings",
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.text_subtle)
                            .child(profile_summary_text(ignored_count, purge_count, loc)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("btn-settings-export-profile")
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .cursor_pointer()
                            .px(px(11.0))
                            .py(px(6.0))
                            .rounded(px(8.0))
                            .bg(p.accent_soft)
                            .border_1()
                            .border_color(p.accent)
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.accent_text)
                            .on_click(cx.listener(|this, _, _, cx| {
                                let snapshot = this.settings.clone();
                                let prompt = export_prompt(current_locale());
                                let default_name = format!(
                                    "AppCycle-Settings-{}.json",
                                    compact_local_timestamp_now()
                                );
                                cx.spawn(async move |this, cx| {
                                    let res = cx
                                        .background_executor()
                                        .spawn(async move {
                                            let path = pick_export_json_with_prompt(
                                                &default_name,
                                                prompt,
                                            )?;
                                            Some(export_settings_profile_to_path(&snapshot, &path))
                                        })
                                        .await;
                                    if let Some(outcome) = res {
                                        let _ = this.update(cx, |view, cx| match outcome {
                                            Ok(saved_path) => {
                                                let short = shorten_home(&saved_path);
                                                let msg =
                                                    export_success_toast(&short, current_locale());
                                                view.push_history(
                                                    HistoryKind::Config,
                                                    msg.clone(),
                                                    short,
                                                    None,
                                                );
                                                view.set_toast(msg, cx);
                                            }
                                            Err(err) => view.set_toast(err, cx),
                                        });
                                    }
                                })
                                .detach();
                            }))
                            .child(pick_for(loc, "导出配置", "Export Profile")),
                    )
                    .child(
                        div()
                            .id("btn-settings-import-profile")
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .cursor_pointer()
                            .px(px(11.0))
                            .py(px(6.0))
                            .rounded(px(8.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border_strong)
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.text)
                            .hover(|s| s.bg(p.surface_hover))
                            .on_click(cx.listener(|_this, _, _, cx| {
                                let prompt = import_prompt(current_locale());
                                cx.spawn(async move |this, cx| {
                                    let res = cx
                                        .background_executor()
                                        .spawn(async move {
                                            let path = pick_import_json_with_prompt(prompt)?;
                                            Some((
                                                path.clone(),
                                                import_settings_profile_from_path(&path),
                                            ))
                                        })
                                        .await;
                                    if let Some((path, outcome)) = res {
                                        let _ = this.update(cx, |view, cx| match outcome {
                                            Ok(result) => {
                                                view.apply_imported_settings_profile(
                                                    path, result, cx,
                                                );
                                            }
                                            Err(err) => view.set_toast(err, cx),
                                        });
                                    }
                                })
                                .detach();
                            }))
                            .child(pick_for(loc, "导入配置", "Import Profile")),
                    )
                    .child(
                        div()
                            .id("btn-settings-reveal-config")
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .cursor_pointer()
                            .px(px(11.0))
                            .py(px(6.0))
                            .rounded(px(8.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border_strong)
                            .text_size(px(12.0))
                            .text_color(p.text_muted)
                            .hover(|s| s.bg(p.surface_hover).text_color(p.text))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let cur_loc = current_locale();
                                let Some(path) = AppSettings::settings_path() else {
                                    this.set_toast(
                                        pick_for(
                                            cur_loc,
                                            "无法定位用户主目录",
                                            "Unable to locate home directory",
                                        ),
                                        cx,
                                    );
                                    return;
                                };
                                if !path.exists()
                                    && let Err(err) = this.settings.save()
                                {
                                    this.set_toast(err, cx);
                                    return;
                                }
                                match reveal_in_finder(&path.to_string_lossy()) {
                                    Ok(()) => {
                                        let short = shorten_home(&path);
                                        this.set_toast(reveal_success_toast(&short, cur_loc), cx);
                                    }
                                    Err(err) => this.set_toast(err, cx),
                                }
                            }))
                            .child(pick_for(loc, "定位配置", "Reveal Config")),
                    ),
            )
    }

    fn apply_imported_settings_profile(
        &mut self,
        source_path: PathBuf,
        result: SettingsProfileImportResult,
        cx: &mut Context<Self>,
    ) {
        let prev_autostart = self.settings.launch_at_login;
        self.settings = result.settings.clone();
        self.recording_shortcut = None;
        self.theme = if self.settings.dark_mode {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };

        if self.settings.launch_at_login != prev_autostart
            && set_login_autostart(self.settings.launch_at_login).is_err()
        {
            self.settings.launch_at_login = prev_autostart;
        }

        if self.settings.menu_bar_resident {
            if !self.enable_tray(cx) {
                self.settings.menu_bar_resident = false;
            }
        } else {
            self.disable_tray(cx);
        }

        if self.settings.offline_mode {
            self.discover_results.clear();
            self.self_update.available = None;
        }

        self.apply_language_change(cx);

        let cur_loc = current_locale();
        let short = shorten_home(&source_path);
        let msg = import_success_toast(&result, cur_loc);
        self.push_history(HistoryKind::Config, msg.clone(), short, None);
        self.set_toast(msg, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_dialogs_name_the_right_json_document() {
        for (loc, purpose) in [(Locale::ZhHans, "配置"), (Locale::En, "settings")] {
            for prompt in [import_prompt(loc), export_prompt(loc)] {
                assert!(prompt.contains("AppCycle") && prompt.contains(purpose));
                assert!(prompt.contains("JSON"));
                assert!(!prompt.contains("自定义源") && !prompt.contains("custom sources"));
            }
            assert_ne!(import_prompt(loc), export_prompt(loc));
        }
    }

    #[test]
    fn settings_profile_toasts_and_summary_cover_both_locales() {
        let res = SettingsProfileImportResult {
            settings: AppSettings::default(),
            schema_version: 1,
            purge_roots_count: 3,
            ignored_rules_count: 5,
        };
        let zh_imp = import_success_toast(&res, Locale::ZhHans);
        let en_imp = import_success_toast(&res, Locale::En);
        assert!(zh_imp.contains('5') && zh_imp.contains('3'));
        assert!(en_imp.contains('5') && en_imp.contains('3'));

        assert!(
            export_success_toast("~/Downloads/p.json", Locale::ZhHans)
                .contains("~/Downloads/p.json")
        );
        assert!(
            export_success_toast("~/Downloads/p.json", Locale::En).contains("~/Downloads/p.json")
        );
        assert!(
            reveal_success_toast("~/Library/settings.json", Locale::ZhHans)
                .contains("~/Library/settings.json")
        );
        assert!(
            reveal_success_toast("~/Library/settings.json", Locale::En)
                .contains("~/Library/settings.json")
        );

        let zh_sum = profile_summary_text(5, 3, Locale::ZhHans);
        let en_sum = profile_summary_text(5, 3, Locale::En);
        assert!(zh_sum.contains('5') && zh_sum.contains('3'));
        assert!(en_sum.contains('5') && en_sum.contains('3'));
    }
}
