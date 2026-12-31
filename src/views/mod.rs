pub mod adopt_actions;
pub mod adopt_modal;
pub mod apfs_snapshots_view;
pub mod app_detail;
pub mod app_detail_extra;
pub mod app_runtime_strip;
pub mod apps_list;
pub mod apps_page;
pub mod brew_console;
pub mod brew_hub_extra;
pub mod brew_hub_view;
pub mod btm_actions;
pub mod btm_view;
pub mod cleanup_modal;
pub mod cleanup_page;
pub mod command_palette;
pub mod custom_source_form;
pub mod custom_source_modal;
pub mod default_apps_view;
pub mod discover_page;
pub mod doctor_view;
pub mod extensions_search;
pub mod extensions_view;
pub mod history_page;
pub mod large_files_view;
pub mod migration_actions;
pub mod migration_modal;
pub mod purge_view;
pub mod reset_modal;
pub mod roadmap_confirm;
pub mod roadmap_state;
pub mod rollback_vault_view;
pub mod runtime_family_row;
pub mod runtime_page;
pub mod runtime_ports_orphans;
pub mod security_audit_view;
pub mod self_update_modal;
pub mod settings_page;
mod settings_profile;
pub mod settings_shortcuts;
pub mod shortcuts_modal;
pub mod sidebar;
pub(crate) mod snapshot_prompt;
pub mod space_lens_view;
pub mod startup_extra;
pub mod startup_page;
pub mod storage_trend_view;
pub mod sudo_modal;
pub mod tray_popover;
pub mod tray_runtime_card;
pub mod uninstall_modal;
pub mod universal_slim_view;
pub mod updates_actions;
pub mod updates_banners;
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
        .px(px(10.0))
        .py(px(8.0))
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
        .child(
            div()
                .text_size(px(12.0))
                .text_color(p.text)
                .truncate()
                .child(value),
        )
}
