#[path = "custom_source_modal/health.rs"]
pub(crate) mod health;

use appcycle_core::discover::{
    CustomSourceEntry, DiscoverSource, delete_custom_source_entry, ensure_custom_sources_template,
    export_custom_sources_to_file, import_custom_sources_from_file,
    load_custom_source_entries_checked, pick_export_json_path, pick_import_json_path,
};
use appcycle_core::trash::reveal_in_finder;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    ParentElement, StatefulInteractiveElement, Styled, Window, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{brew as i18n, current_locale, pick_for};
use crate::ui::badge;
use crate::views::custom_source_form::CustomSourceForm;

#[derive(Clone, Debug)]
pub(crate) struct CustomSourceModalState {
    pub(crate) entries: Vec<CustomSourceEntry>,
    pub(crate) form: Option<CustomSourceForm>,
    read_error: Option<String>,
}

impl CustomSourceModalState {
    fn loaded(result: Result<Vec<CustomSourceEntry>, String>) -> Self {
        let (entries, read_error) = match result {
            Ok(entries) => (entries, None),
            Err(message) => (Vec::new(), Some(message)),
        };
        Self {
            entries,
            form: None,
            read_error,
        }
    }
}

impl AppCycleView {
    pub(crate) fn open_custom_source_modal(&mut self, cx: &mut Context<Self>) {
        self.search_focused = false;
        self.discover_focused = false;
        health::clear_custom_health_cache();
        let result = load_custom_source_entries_checked();
        self.custom_source_modal = Some(CustomSourceModalState::loaded(result));
        cx.notify();
    }

    fn render_source_reveal(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.p();
        div()
            .id("cs-reveal-btn")
            .cursor_pointer()
            .px(px(11.0))
            .py(px(6.0))
            .rounded(px(7.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border)
            .text_size(px(11.0))
            .text_color(p.text_muted)
            .hover(|s| s.text_color(p.text))
            .on_click(cx.listener(|this, _, _, cx| {
                let result = ensure_custom_sources_template()
                    .and_then(|path| reveal_in_finder(&path.to_string_lossy()));
                match result {
                    Ok(()) => this.set_toast(
                        pick_for(
                            current_locale(),
                            "已在 Finder 中定位自定义源",
                            "Revealed custom sources in Finder",
                        ),
                        cx,
                    ),
                    Err(err) => this.set_toast(err, cx),
                }
            }))
            .child(pick_for(current_locale(), "定位文件", "Reveal File"))
            .into_any_element()
    }

    pub(crate) fn handle_custom_source_modal_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let mods = event.keystroke.modifiers;
        let cmd = mods.platform && !mods.control && !mods.alt;
        let has_form = self
            .custom_source_modal
            .as_ref()
            .is_some_and(|m| m.form.is_some());
        if has_form && cmd && matches!(key.to_ascii_lowercase().as_str(), "v" | "c" | "x" | "a") {
            let handled = match key.to_ascii_lowercase().as_str() {
                "v" => self.paste_into_active_input(window, cx),
                "c" => self.copy_active_input(cx),
                "x" => self.cut_active_input(window, cx),
                "a" => self.select_all_active_input(cx),
                _ => false,
            };
            if handled {
                cx.stop_propagation();
            }
            return;
        }
        if has_form && self.handle_active_text_edit_key(event, window, cx) {
            return;
        }
        let Some(modal) = self.custom_source_modal.as_mut() else {
            return;
        };
        if let Some(form) = modal.form.as_mut() {
            if form.marked_range.is_some() {
                return;
            }
            match key {
                "escape" => {
                    self.text_selection_anchor = None;
                    modal.form = None;
                    cx.notify();
                }
                "tab" => {
                    self.text_selection_anchor = None;
                    form.set_active_field(form.active_field.next());
                    cx.notify();
                }
                _ => {}
            }
            return;
        }
        if key == "escape" {
            health::clear_custom_health_cache();
            self.custom_source_modal = None;
            cx.notify();
        }
    }

    pub(crate) fn refresh_discover_if_custom(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.discover_source,
            DiscoverSource::Custom | DiscoverSource::All
        ) {
            self.trigger_discover_search(cx);
        }
    }

    pub(crate) fn render_custom_source_modal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let Some(state) = self.custom_source_modal.clone() else {
            return div().into_any_element();
        };

        let subtitle = if state.read_error.is_some() {
            pick_for(
                loc,
                "原文件已保留，修复后请重试",
                "Your file is unchanged. Fix it and try again.",
            )
        } else {
            pick_for(
                loc,
                "管理软件源和 JSON 备份",
                "Manage sources and JSON backups",
            )
        };
        let header =
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(if let Some(f) = &state.form {
                                    if f.editing_index.is_some() {
                                        pick_for(loc, "编辑自定义源条目", "Edit Custom Source")
                                    } else {
                                        pick_for(loc, "新增自定义源条目", "Add Custom Source")
                                    }
                                } else {
                                    pick_for(loc, "管理自定义源", "Manage Custom Sources")
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.text_muted)
                                .child(subtitle),
                        ),
                )
                .child(
                    div()
                        .id("cs-modal-close")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(6.0))
                        .text_size(px(14.0))
                        .text_color(p.text_subtle)
                        .hover(|s| s.bg(p.surface_hover).text_color(p.text))
                        .on_click(cx.listener(|this, _, _, cx| {
                            health::clear_custom_health_cache();
                            this.custom_source_modal = None;
                            cx.notify();
                        }))
                        .child("×"),
                );

        let body: AnyElement = if let Some(error) = state.read_error {
            div()
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .p(px(12.0))
                        .rounded(px(8.0))
                        .bg(p.warning_soft)
                        .text_size(px(12.0))
                        .text_color(p.text)
                        .child(error),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .child(self.render_source_reveal(cx))
                        .child(
                            div()
                                .id("cs-retry")
                                .cursor_pointer()
                                .px(px(12.0))
                                .py(px(6.0))
                                .rounded(px(7.0))
                                .bg(p.accent)
                                .text_size(px(12.0))
                                .text_color(rgb(0xffffff))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_custom_source_modal(cx);
                                }))
                                .child(pick_for(loc, "重试", "Retry")),
                        ),
                )
                .into_any_element()
        } else if let Some(form) = state.form {
            self.render_custom_source_form(&form, cx).into_any_element()
        } else {
            self.render_custom_source_list(&state.entries, cx)
                .into_any_element()
        };

        div()
            .id("custom-source-backdrop")
            .occlude()
            .absolute()
            .inset_0()
            .bg(gpui::rgba(0x00000088))
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    health::clear_custom_health_cache();
                    this.custom_source_modal = None;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .id("custom-source-dialog")
                    .occlude()
                    .w(px(620.0))
                    .max_h(px(560.0))
                    .p(px(20.0))
                    .rounded(px(14.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border_strong)
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(header)
                    .child(body),
            )
            .into_any_element()
    }

    fn render_custom_source_list(
        &self,
        entries: &[CustomSourceEntry],
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let list = div()
            .id("cs-list-scroll")
            .flex_1()
            .max_h(px(336.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .when(entries.is_empty(), |d| {
                d.child(
                    div()
                        .p(px(28.0))
                        .rounded(px(10.0))
                        .bg(p.surface_elevated)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(12.0))
                        .text_color(p.text_subtle)
                        .child(pick_for(
                            loc,
                            "暂无自定义源条目，点击下方「+ 新增条目」或「导入 JSON」",
                            "No custom sources yet. Click \"+ Add Entry\" or \"Import JSON\" below.",
                        )),
                )
            })
            .children(entries.iter().enumerate().map(|(idx, e)| {
                let entry_edit = e.clone();
                let name_del = e.name.clone();
                div()
                    .px(px(12.0))
                    .py(px(10.0))
                    .rounded(px(10.0))
                    .bg(p.surface_elevated)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.text)
                                            .child(e.name.clone()),
                                    )
                                    .when(!e.version.is_empty(), |d| {
                                        d.child(badge(
                                            format!("v{}", e.version),
                                            p.track,
                                            p.text_subtle,
                                        ))
                                    })
                                    .when_some(e.cask.clone(), |d, c| {
                                        d.child(badge(
                                            format!("cask: {}", c),
                                            p.accent_soft,
                                            p.accent_text,
                                        ))
                                    })
                                    .when_some(
                                        self.render_custom_entry_health_badge(idx, e),
                                        |d, b| d.child(b),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.text_muted)
                                    .overflow_hidden()
                                    .child(if !e.desc.is_empty() {
                                        e.desc.clone()
                                    } else {
                                        e.url.clone().unwrap_or_default()
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .when_some(
                                self.render_custom_copy_url_btn(idx, e, cx),
                                |d, btn| d.child(btn),
                            )
                            .child(
                                div()
                                    .id(("cs-edit", idx))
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
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        if let Some(m) = this.custom_source_modal.as_mut() {
                                            m.form = Some(CustomSourceForm::from_entry(
                                                idx,
                                                &entry_edit,
                                            ));
                                            this.focus_handle.focus(window, cx);
                                            cx.notify();
                                        }
                                    }))
                                    .child(pick_for(loc, "编辑", "Edit")),
                            )
                            .child(
                                div()
                                    .id(("cs-del", idx))
                                    .cursor_pointer()
                                    .px(px(9.0))
                                    .py(px(4.0))
                                    .rounded(px(6.0))
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_size(px(11.0))
                                    .text_color(p.danger)
                                    .hover(|s| s.border_color(p.danger))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        match delete_custom_source_entry(idx) {
                                            Ok(next) => {
                                                health::clear_custom_health_cache();
                                                if let Some(m) = this.custom_source_modal.as_mut() {
                                                    m.entries = next;
                                                }
                                                this.refresh_discover_if_custom(cx);
                                                this.set_toast(
                                                    i18n::toast_cs_deleted(
                                                        current_locale(),
                                                        &name_del,
                                                    ),
                                                    cx,
                                                );
                                            }
                                            Err(err) => this.set_toast(err, cx),
                                        }
                                    }))
                                    .child(pick_for(loc, "删除", "Delete")),
                            ),
                    )
            }));

        let footer = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .pt(px(4.0))
            .border_t_1()
            .border_color(p.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("cs-import-btn")
                            .cursor_pointer()
                            .px(px(11.0))
                            .py(px(6.0))
                            .rounded(px(7.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border_strong)
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .hover(|s| s.border_color(p.accent).text_color(p.text))
                            .on_click(cx.listener(|_this, _, _, cx| {
                                cx.spawn(async move |this, cx| {
                                    let res = cx
                                        .background_executor()
                                        .spawn(async move {
                                            let path = pick_import_json_path()?;
                                            Some(import_custom_sources_from_file(&path))
                                        })
                                        .await;
                                    if let Some(outcome) = res {
                                        let _ = this.update(cx, |view, cx| match outcome {
                                            Ok((entries, count)) => {
                                                health::clear_custom_health_cache();
                                                if let Some(m) = view.custom_source_modal.as_mut() {
                                                    m.entries = entries;
                                                }
                                                view.refresh_discover_if_custom(cx);
                                                view.set_toast(
                                                    i18n::toast_cs_imported(
                                                        current_locale(),
                                                        count,
                                                    ),
                                                    cx,
                                                );
                                            }
                                            Err(err) => view.set_toast(err, cx),
                                        });
                                    }
                                })
                                .detach();
                            }))
                            .child(pick_for(loc, "导入 JSON", "Import JSON")),
                    )
                    .child(
                        div()
                            .id("cs-export-btn")
                            .cursor_pointer()
                            .px(px(11.0))
                            .py(px(6.0))
                            .rounded(px(7.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border_strong)
                            .text_size(px(11.0))
                            .text_color(p.text_muted)
                            .hover(|s| s.border_color(p.accent).text_color(p.text))
                            .on_click(cx.listener(|_this, _, _, cx| {
                                cx.spawn(async move |this, cx| {
                                    let res = cx
                                        .background_executor()
                                        .spawn(async move {
                                            let path = pick_export_json_path(
                                                "appcycle-custom-sources.json",
                                            )?;
                                            Some(export_custom_sources_to_file(&path))
                                        })
                                        .await;
                                    if let Some(outcome) = res {
                                        let _ = this.update(cx, |view, cx| match outcome {
                                            Ok(count) => view.set_toast(
                                                i18n::toast_cs_exported(current_locale(), count),
                                                cx,
                                            ),
                                            Err(err) => view.set_toast(err, cx),
                                        });
                                    }
                                })
                                .detach();
                            }))
                            .child(pick_for(loc, "导出 JSON", "Export JSON")),
                    )
                    .child(self.render_source_reveal(cx)),
            )
            .child(
                div()
                    .id("cs-add-btn")
                    .cursor_pointer()
                    .px(px(14.0))
                    .py(px(6.0))
                    .rounded(px(7.0))
                    .bg(p.accent)
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(0xffffff))
                    .hover(|s| s.opacity(0.9))
                    .on_click(cx.listener(|this, _, window, cx| {
                        if let Some(m) = this.custom_source_modal.as_mut() {
                            m.form = Some(CustomSourceForm::new_empty());
                            this.focus_handle.focus(window, cx);
                            cx.notify();
                        }
                    }))
                    .child(pick_for(loc, "+ 新增条目", "+ Add Entry")),
            );

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(self.render_custom_list_health_bar(entries, cx))
            .child(list)
            .child(footer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unreadable_sources_keep_the_editor_closed_until_retry() {
        let failed = CustomSourceModalState::loaded(Err("invalid".into()));
        assert_eq!(failed.read_error.as_deref(), Some("invalid"));
        assert!(failed.entries.is_empty() && failed.form.is_none());
        let empty = CustomSourceModalState::loaded(Ok(Vec::new()));
        assert!(empty.read_error.is_none() && empty.entries.is_empty());
    }
}
