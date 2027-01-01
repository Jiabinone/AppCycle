use std::ops::Range;
use std::sync::Arc;

use appcycle_core::discover::CustomSourceEntry;
use gpui::prelude::FluentBuilder;
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{brew as i18n, current_locale, pick_for};
use crate::search_ime::ActiveTextSlot;
use crate::search_input::clamp_char_boundary;
use crate::text_input_ui::TextSurfaceConfig;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum CustomSourceField {
    Name,
    Desc,
    Version,
    Url,
    Cask,
}

impl CustomSourceField {
    pub(crate) fn next(self) -> Self {
        match self {
            Self::Name => Self::Desc,
            Self::Desc => Self::Version,
            Self::Version => Self::Url,
            Self::Url => Self::Cask,
            Self::Cask => Self::Name,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct CustomSourceForm {
    editor: Arc<()>,
    pub(crate) editing_index: Option<usize>,
    pub(crate) active_field: CustomSourceField,
    pub(crate) name: String,
    pub(crate) desc: String,
    pub(crate) version: String,
    pub(crate) url: String,
    pub(crate) cask: String,
    pub(crate) cursor: usize,
    pub(crate) marked_range: Option<Range<usize>>,
}

impl CustomSourceForm {
    pub(crate) fn new_empty() -> Self {
        Self {
            editor: Arc::new(()),
            editing_index: None,
            active_field: CustomSourceField::Name,
            name: String::new(),
            desc: String::new(),
            version: String::new(),
            url: String::new(),
            cask: String::new(),
            cursor: 0,
            marked_range: None,
        }
    }

    pub(crate) fn from_entry(index: usize, e: &CustomSourceEntry) -> Self {
        let name = e.name.clone();
        let cursor = name.len();
        Self {
            editor: Arc::new(()),
            editing_index: Some(index),
            active_field: CustomSourceField::Name,
            name,
            desc: e.desc.clone(),
            version: e.version.clone(),
            url: e.url.clone().unwrap_or_default(),
            cask: e.cask.clone().unwrap_or_default(),
            cursor,
            marked_range: None,
        }
    }

    pub(crate) fn active_text(&self) -> &str {
        match self.active_field {
            CustomSourceField::Name => &self.name,
            CustomSourceField::Desc => &self.desc,
            CustomSourceField::Version => &self.version,
            CustomSourceField::Url => &self.url,
            CustomSourceField::Cask => &self.cask,
        }
    }

    pub(crate) fn active_text_mut(&mut self) -> &mut String {
        match self.active_field {
            CustomSourceField::Name => &mut self.name,
            CustomSourceField::Desc => &mut self.desc,
            CustomSourceField::Version => &mut self.version,
            CustomSourceField::Url => &mut self.url,
            CustomSourceField::Cask => &mut self.cask,
        }
    }

    pub(crate) fn set_active_field(&mut self, field: CustomSourceField) {
        self.active_field = field;
        self.cursor = self.active_text().len();
        self.marked_range = None;
    }

    pub(crate) fn to_entry(&self) -> CustomSourceEntry {
        CustomSourceEntry {
            name: self.name.clone(),
            desc: self.desc.clone(),
            version: self.version.clone(),
            url: (!self.url.trim().is_empty()).then(|| self.url.clone()),
            cask: (!self.cask.trim().is_empty()).then(|| self.cask.clone()),
        }
    }
}

impl AppCycleView {
    pub(crate) fn render_custom_source_form(
        &self,
        form: &CustomSourceForm,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let [(n_l, n_p), (d_l, d_p), (v_l, v_p), (u_l, u_p), (c_l, c_p)] =
            i18n::cs_field_labels(loc);
        let url_snapshot = form.url.clone();
        let back_editor = form.editor.clone();
        let save_editor = form.editor.clone();
        let fields = [
            (CustomSourceField::Name, n_l, n_p, form.name.clone()),
            (CustomSourceField::Desc, d_l, d_p, form.desc.clone()),
            (CustomSourceField::Version, v_l, v_p, form.version.clone()),
            (CustomSourceField::Url, u_l, u_p, form.url.clone()),
            (CustomSourceField::Cask, c_l, c_p, form.cask.clone()),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .children(
                fields
                    .into_iter()
                    .enumerate()
                    .map(|(i, (field, label, ph, val))| {
                        let active = form.active_field == field;
                        let slot = ActiveTextSlot::CustomForm(field);
                        let field_surface = self.render_text_surface(
                            TextSurfaceConfig {
                                id: format!("cs-field-surface-{i}").into(),
                                slot,
                                text: val,
                                placeholder: ph.to_string(),
                                font_size: 12.0,
                                focused: active,
                                masked: false,
                                selection: self.selection_for_slot(slot),
                                marked_range: if active {
                                    form.marked_range.clone()
                                } else {
                                    None
                                },
                            },
                            cx,
                        );

                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(p.text_muted)
                                            .child(label),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .when(field == CustomSourceField::Url, |d| {
                                                d.child(
                                                    self.render_github_autofill_btn(
                                                        &url_snapshot,
                                                        cx,
                                                    ),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .id(("cs-paste", i))
                                                    .cursor_pointer()
                                                    .text_size(px(10.0))
                                                    .text_color(p.accent_text)
                                                    .on_click(cx.listener(
                                                        move |this, _, window, cx| {
                                                            if let Some(clip) =
                                                                Self::read_clipboard_text(cx)
                                                                && let Some(f) = this
                                                                    .custom_source_modal
                                                                    .as_mut()
                                                                    .and_then(|m| m.form.as_mut())
                                                            {
                                                                f.set_active_field(field);
                                                                let cleaned = clip
                                                                    .trim()
                                                                    .replace(['\r', '\n'], " ");
                                                                let cur = f.cursor;
                                                                let t = f.active_text_mut();
                                                                let c = clamp_char_boundary(t, cur);
                                                                t.insert_str(c, &cleaned);
                                                                f.cursor = c + cleaned.len();
                                                                this.clear_text_selection();
                                                                this.focus_handle.focus(window, cx);
                                                                window.notify_text_input_changed(
                                                                    &this.focus_handle,
                                                                );
                                                                cx.notify();
                                                            }
                                                        },
                                                    ))
                                                    .child(pick_for(loc, "粘贴", "Paste")),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .id(("cs-field", i))
                                    .relative()
                                    .cursor_text()
                                    .h(px(34.0))
                                    .px(px(10.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(if active { p.accent } else { p.border })
                                    .flex()
                                    .items_center()
                                    .overflow_hidden()
                                    .child(field_surface),
                            )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.0))
                    .pt(px(8.0))
                    .border_t_1()
                    .border_color(p.border)
                    .child(
                        div()
                            .id("cs-form-cancel")
                            .cursor_pointer()
                            .px(px(14.0))
                            .py(px(6.0))
                            .rounded(px(7.0))
                            .bg(p.surface_elevated)
                            .border_1()
                            .border_color(p.border)
                            .text_size(px(12.0))
                            .text_color(p.text_muted)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(m) = this.custom_source_modal.as_ref()
                                    && let Some(form) = &m.form
                                    && Arc::ptr_eq(&form.editor, &back_editor)
                                {
                                    this.open_custom_source_modal(cx);
                                }
                            }))
                            .child(pick_for(loc, "返回列表", "Back")),
                    )
                    .child(
                        div()
                            .id("cs-form-save")
                            .cursor_pointer()
                            .px(px(16.0))
                            .py(px(6.0))
                            .rounded(px(7.0))
                            .bg(p.accent)
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(0xffffff))
                            .hover(|s| s.opacity(0.9))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let Some(m) = this.custom_source_modal.as_mut() else {
                                    return;
                                };
                                let Some(form) = &m.form else {
                                    return;
                                };
                                if !Arc::ptr_eq(&form.editor, &save_editor) {
                                    return;
                                }
                                if form.marked_range.is_some() {
                                    this.set_toast(
                                        pick_for(
                                            current_locale(),
                                            "请先确认输入法候选词",
                                            "Finish composing text before saving",
                                        ),
                                        cx,
                                    );
                                    return;
                                }
                                match m.entries.upsert(form.editing_index, form.to_entry()) {
                                    Ok(next) => {
                                        m.replace_list(next);
                                        this.clear_text_selection();
                                        this.refresh_discover_if_custom(cx);
                                        this.set_toast(
                                            pick_for(
                                                current_locale(),
                                                "已保存自定义源条目",
                                                "Saved custom source entry",
                                            ),
                                            cx,
                                        );
                                    }
                                    Err(err) => this.set_toast(err, cx),
                                }
                            }))
                            .child(pick_for(loc, "保存", "Save")),
                    ),
            )
    }
}
