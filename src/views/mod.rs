pub mod adopt_actions;
pub mod adopt_modal;
pub mod app_detail;
pub mod apps_list;
pub mod apps_page;
pub mod cleanup_modal;
pub mod cleanup_page;
pub mod command_palette;
pub mod custom_source_form;
pub mod custom_source_modal;
pub mod discover_page;
pub mod history_page;
pub mod reset_modal;
pub mod self_update_modal;
pub mod settings_page;
pub mod settings_shortcuts;
pub mod shortcuts_modal;
pub mod sidebar;
pub mod startup_page;
pub mod uninstall_modal;
pub mod updates_ignored;
pub mod updates_page;

use std::path::PathBuf;

use gpui::{IntoElement, ParentElement, Styled, div, px};

use crate::theme::Palette;

pub(crate) fn bundled_asset_path(filename: &str) -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(macos_dir) = exe.parent()
    {
        let res_path = macos_dir.join("../Resources").join(filename);
        if res_path.exists() {
            return res_path;
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join(filename)
}

pub(crate) fn meta_tile(label: &'static str, value: String, p: Palette) -> impl IntoElement {
    div()
        .p(px(10.0))
        .rounded(px(9.0))
        .bg(p.surface_elevated)
        .border_1()
        .border_color(p.border)
        .flex()
        .flex_col()
        .gap(px(2.0))
        .min_w(px(0.0))
        .child(
            div()
                .text_size(px(10.0))
                .text_color(p.text_subtle)
                .child(label),
        )
        .child(div().text_size(px(12.0)).text_color(p.text).child(value))
}
