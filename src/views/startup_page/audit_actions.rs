use std::path::Path;

use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::fs_utils::shorten_home;
use appcycle_core::startup::audit::{
    export_startup_audit_markdown_to_downloads, format_startup_audit_markdown,
    format_startup_plist_summary, inspect_startup_plist,
};
use appcycle_core::startup::scan_startup_items;
use appcycle_core::{HistoryKind, StartupItem};
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, startup as i18n, startup::audit as i18n_audit};
use crate::theme::Palette;

enum PlistCopyError {
    Inspect(String),
    Copy(String),
}

fn header_action_btn(id: &'static str, label: &'static str, p: Palette) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .cursor_pointer()
        .px(px(10.0))
        .py(px(6.0))
        .rounded(px(8.0))
        .bg(p.surface_elevated)
        .border_1()
        .border_color(p.border_strong)
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.text)
        .hover(|s| s.bg(p.surface_hover))
        .child(label)
}

impl AppCycleView {
    pub(crate) fn render_startup_header_actions(&self, cx: &mut Context<Self>) -> AnyElement {
        let loc = current_locale();
        let p = self.p();

        let copy_report_btn = header_action_btn(
            "btn-startup-copy-report",
            i18n_audit::btn_copy_report(loc),
            p,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            let loc = current_locale();
            let filtered = this.filtered_startup_items();
            let count = filtered.len();
            let filter_label = i18n_audit::filter_report_label(loc, this.startup_filter);
            let md = format_startup_audit_markdown(&filtered, filter_label, loc);
            match copy_text_to_clipboard(&md) {
                Ok(()) => this.set_toast(i18n_audit::toast_copied_audit_report(loc, count), cx),
                Err(err) => this.set_toast(i18n_audit::toast_copy_failed(loc, &err), cx),
            }
        }));

        let export_md_btn = header_action_btn(
            "btn-startup-export-md",
            i18n_audit::btn_export_markdown(loc),
            p,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            let loc = current_locale();
            let filter_label =
                i18n_audit::filter_report_label(loc, this.startup_filter).to_string();
            let owned_items: Vec<StartupItem> =
                this.filtered_startup_items().into_iter().cloned().collect();
            cx.spawn(async move |this, cx| {
                let label_bg = filter_label.clone();
                let res = cx
                    .background_executor()
                    .spawn(async move {
                        let refs: Vec<&StartupItem> = owned_items.iter().collect();
                        export_startup_audit_markdown_to_downloads(&refs, &label_bg, loc)
                    })
                    .await;
                let _ = this.update(cx, |view, cx| {
                    let cur_loc = current_locale();
                    match res {
                        Ok(path) => {
                            let short = shorten_home(&path);
                            view.push_history(
                                HistoryKind::Config,
                                i18n_audit::history_export_title(cur_loc),
                                i18n_audit::history_export_detail(&filter_label, &short),
                                None,
                            );
                            view.set_toast(
                                i18n_audit::toast_exported_audit_report(cur_loc, &short),
                                cx,
                            );
                        }
                        Err(err) => {
                            view.set_toast(
                                i18n_audit::toast_export_audit_failed(cur_loc, &err),
                                cx,
                            );
                        }
                    }
                });
            })
            .detach();
        }));

        let refresh_btn = header_action_btn("btn-startup-refresh", i18n_audit::btn_refresh(loc), p)
            .on_click(cx.listener(|_this, _, _, cx| {
                cx.spawn(async move |this, cx| {
                    let items = cx
                        .background_executor()
                        .spawn(async move { scan_startup_items() })
                        .await;
                    let _ = this.update(cx, |view, cx| {
                        let count = items.len();
                        view.startup_items = items;
                        view.set_toast(i18n::toast_refreshed_startup(current_locale(), count), cx);
                    });
                })
                .detach();
            }));

        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(copy_report_btn)
            .child(export_md_btn)
            .child(refresh_btn)
            .into_any_element()
    }

    pub(crate) fn render_startup_copy_plist_btn(
        &self,
        id: usize,
        item: &StartupItem,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let loc = current_locale();
        let item_for_copy = item.clone();
        div()
            .id(("startup-copy-plist", id))
            .cursor_pointer()
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(6.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border)
            .text_size(px(11.0))
            .text_color(p.text_muted)
            .hover(|s| s.border_color(p.accent))
            .on_click(cx.listener(move |_this, _, _, cx| {
                let loc = current_locale();
                let item_bg = item_for_copy.clone();
                cx.spawn(async move |this, cx| {
                    let res = cx
                        .background_executor()
                        .spawn(async move {
                            let info = inspect_startup_plist(Path::new(&item_bg.path))
                                .map_err(PlistCopyError::Inspect)?;
                            let summary = format_startup_plist_summary(&item_bg, &info, loc);
                            copy_text_to_clipboard(&summary).map_err(PlistCopyError::Copy)?;
                            Ok::<(String, Option<String>), PlistCopyError>((
                                info.label,
                                info.command_line,
                            ))
                        })
                        .await;
                    let _ = this.update(cx, |view, cx| {
                        let cur_loc = current_locale();
                        match res {
                            Ok((label, cmd)) => {
                                view.set_toast(
                                    i18n_audit::toast_copied_plist(cur_loc, &label, cmd.as_deref()),
                                    cx,
                                );
                            }
                            Err(PlistCopyError::Inspect(err)) => {
                                view.set_toast(
                                    i18n_audit::toast_inspect_plist_failed(cur_loc, &err),
                                    cx,
                                );
                            }
                            Err(PlistCopyError::Copy(err)) => {
                                view.set_toast(i18n_audit::toast_copy_failed(cur_loc, &err), cx);
                            }
                        }
                    });
                })
                .detach();
            }))
            .child(i18n_audit::btn_copy_plist(loc))
    }
}
