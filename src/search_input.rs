use gpui::{Context, KeyDownEvent, Window};

use crate::app_view::{AppCycleView, NavSection};
use crate::i18n::{apps as t, current_locale};
use crate::search_ime::ActiveTextSlot;
use crate::text_edit::{
    delete_backward, delete_forward, move_end, move_home, move_left, move_right,
};
use crate::views::roadmap_state::{
    DiscoverSubTab, InlineSearchKind, ResetModalUiState, StartupSubTab, TextInputField,
};

fn dismiss_reset_modal_if_idle(
    reset_confirm_app_id: &mut Option<usize>,
    reset_modal: &mut ResetModalUiState,
) -> bool {
    if reset_confirm_app_id.is_none() || reset_modal.busy {
        return false;
    }
    *reset_confirm_app_id = None;
    *reset_modal = ResetModalUiState::default();
    true
}

impl AppCycleView {
    pub(crate) fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let cmd = event.keystroke.modifiers.platform
            && !event.keystroke.modifiers.control
            && !event.keystroke.modifiers.alt;

        if self.sudo_modal.is_some() {
            self.handle_sudo_modal_key(event, window, cx);
            return;
        }

        if let Some(ref cm) = self.confirm_modal {
            if key == "escape" {
                self.cancel_native_confirm_modal(cx);
            } else if !cm.danger && !cmd && matches!(key, "enter" | "return") {
                self.accept_native_confirm_modal(cx);
            }
            return;
        }

        if key == "escape" {
            if self.dismiss_uninstall_modal()
                || std::mem::take(&mut self.cleanup_modal_open)
                || std::mem::take(&mut self.confirm_disable_trash_open)
                || std::mem::take(&mut self.shortcuts_modal_open)
                || self.startup_delete_confirm.take().is_some()
                || self.roadmap.pending_confirm.take().is_some()
                || self.adopt.dismiss_modal()
            {
                cx.notify();
                return;
            }
            if crate::views::apps_page::bulk_ops::is_bulk_confirm_open() {
                if crate::views::apps_page::bulk_ops::dismiss_bulk_confirm_if_idle() {
                    cx.notify();
                }
                return;
            }
            if self.reset_confirm_app_id.is_some() {
                if dismiss_reset_modal_if_idle(
                    &mut self.reset_confirm_app_id,
                    &mut self.roadmap.reset_modal,
                ) {
                    cx.notify();
                }
                return;
            }
            if self.roadmap.migration.open {
                if !self.roadmap.migration.installing {
                    self.roadmap.migration.open = false;
                    self.clear_bundle_import_state();
                    cx.notify();
                }
                return;
            }
        }
        if self.custom_source_modal.is_some() {
            self.handle_custom_source_modal_key(event, window, cx);
            return;
        }
        if self.command_palette_open {
            if cmd {
                match key.to_ascii_lowercase().as_str() {
                    "k" => {
                        self.command_palette_open = false;
                        self.command_query.clear();
                        self.command_cursor = 0;
                        self.command_marked_range = None;
                        self.clear_text_selection();
                        cx.stop_propagation();
                        cx.notify();
                        return;
                    }
                    "v" => {
                        if self.paste_into_active_input(window, cx) {
                            cx.stop_propagation();
                        }
                        return;
                    }
                    "c" => {
                        if self.copy_active_input(cx) {
                            cx.stop_propagation();
                        }
                        return;
                    }
                    "x" => {
                        if self.cut_active_input(window, cx) {
                            cx.stop_propagation();
                        }
                        return;
                    }
                    "a" => {
                        if self.select_all_active_input(cx) {
                            cx.stop_propagation();
                        }
                        return;
                    }
                    "q" => {
                        crate::cleanup_before_quit();
                        cx.quit();
                        return;
                    }
                    _ => {}
                }
            }
            // 输入法预编辑期间不抢占方向键、退格或回车，让用户正常选词上屏
            if self.command_marked_range.is_some() {
                return;
            }
            if self.handle_active_text_edit_key(event, window, cx) {
                return;
            }
            match key {
                "escape" => {
                    self.command_palette_open = false;
                    self.command_query.clear();
                    self.command_cursor = 0;
                    self.command_marked_range = None;
                    self.clear_text_selection();
                    cx.notify();
                }
                "up" => {
                    self.command_selected = self.command_selected.saturating_sub(1);
                    cx.notify();
                }
                "down" => {
                    let len = self.command_palette_items().len();
                    if len > 0 {
                        self.command_selected = (self.command_selected + 1).min(len - 1);
                    }
                    cx.notify();
                }
                "enter" | "return" => {
                    let items = self.command_palette_items();
                    if let Some(item) = items.get(self.command_selected) {
                        self.execute_palette_action(item.action.clone(), cx);
                    }
                }
                _ => {}
            }
            return;
        }

        // 录制自定义快捷键模式：捕获 ⌘ + 单字符（按 Esc 取消，自动拦截保留冲突键）
        if let Some(slot) = self.recording_shortcut {
            let loc = current_locale();
            if key == "escape" {
                self.recording_shortcut = None;
                self.set_toast(t::shortcut_record_cancelled(loc), cx);
                return;
            }
            if cmd && key.chars().count() == 1 {
                let reserved = [
                    "1", "2", "3", "4", "5", "6", "7", "/", "k", "a", "c", "x", "v", "w", "q",
                ];
                let key_upper = key.to_uppercase();
                if reserved.contains(&key) {
                    self.set_toast(t::shortcut_reserved_toast(loc, &key_upper), cx);
                    return;
                }
                let conflict = (slot != "search" && self.settings.shortcut_search == key)
                    || (slot != "rescan" && self.settings.shortcut_rescan == key)
                    || (slot != "settings" && self.settings.shortcut_settings == key);
                if conflict {
                    self.set_toast(t::shortcut_conflict_toast(loc, &key_upper), cx);
                    return;
                }
                match slot {
                    "search" => self.settings.shortcut_search = key.to_string(),
                    "rescan" => self.settings.shortcut_rescan = key.to_string(),
                    "settings" => self.settings.shortcut_settings = key.to_string(),
                    _ => {}
                }
                self.recording_shortcut = None;
                self.save_settings(cx);
                self.set_toast(t::shortcut_updated_toast(loc, &key_upper), cx);
                return;
            }
            return;
        }

        // macOS 全局效率快捷键（⌘Q 退出应用，⌘/ 随时呼出速查浮层，⌘W 与点红叉一致：常驻模式下隐藏窗口保留托盘）
        if cmd {
            if key == "q" {
                crate::cleanup_before_quit();
                cx.quit();
                return;
            }
            if key == "w" {
                let keep_resident = self.settings.menu_bar_resident
                    && cx
                        .try_global::<crate::GlobalTrayState>()
                        .map(|s| s.controller.borrow().is_some())
                        .unwrap_or(false);
                cx.spawn(async move |_this, cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(16))
                        .await;
                    cx.update(|_| {
                        if keep_resident {
                            crate::tray::hide_all_windows();
                            crate::tray::set_dock_icon_visible(false);
                        } else {
                            crate::tray::perform_close_key_window();
                        }
                    });
                })
                .detach();
                return;
            }
            if key == "k" {
                self.command_palette_open = !self.command_palette_open;
                self.command_query.clear();
                self.command_cursor = 0;
                self.command_marked_range = None;
                self.command_selected = 0;
                self.search_focused = false;
                if self.command_palette_open {
                    self.refresh_runtime_now(true, cx);
                }
                cx.notify();
                return;
            }
            if key == "/" {
                self.shortcuts_modal_open = !self.shortcuts_modal_open;
                cx.notify();
                return;
            }
            if self.settings.shortcuts_enabled {
                if key == self.settings.shortcut_search {
                    self.clear_all_search_focus();
                    match self.nav {
                        NavSection::Runtime => {
                            self.runtime.search.focus_end();
                            if !self.runtime.search.query.is_empty() {
                                self.text_selection_anchor =
                                    Some((ActiveTextSlot::Inline(InlineSearchKind::Runtime), 0));
                            }
                        }
                        NavSection::Discover
                            if self.roadmap.discover_tab == DiscoverSubTab::Catalog =>
                        {
                            self.discover_focused = true;
                            self.discover_cursor = self.discover_query.len();
                            if !self.discover_query.is_empty() {
                                self.text_selection_anchor =
                                    Some((ActiveTextSlot::DiscoverCatalog, 0));
                            }
                        }
                        NavSection::Discover => {
                            self.roadmap.brew_hub.search.focus_end();
                            if !self.roadmap.brew_hub.search.query.is_empty() {
                                self.text_selection_anchor =
                                    Some((ActiveTextSlot::Inline(InlineSearchKind::BrewHub), 0));
                            }
                        }
                        NavSection::Startup
                            if self.roadmap.startup_tab == StartupSubTab::Extensions =>
                        {
                            self.roadmap.extensions_search.focus_end();
                            if !self.roadmap.extensions_search.query.is_empty() {
                                self.text_selection_anchor =
                                    Some((ActiveTextSlot::Inline(InlineSearchKind::Extensions), 0));
                            }
                        }
                        NavSection::Startup if self.roadmap.startup_tab == StartupSubTab::Btm => {
                            self.roadmap.btm_search.focus_end();
                            if !self.roadmap.btm_search.query.is_empty() {
                                self.text_selection_anchor =
                                    Some((ActiveTextSlot::Inline(InlineSearchKind::Btm), 0));
                            }
                        }
                        _ => {
                            self.nav = NavSection::Apps;
                            self.search_focused = true;
                            self.search_cursor = self.search_query.len();
                            if !self.search_query.is_empty() {
                                self.text_selection_anchor = Some((ActiveTextSlot::AppsSearch, 0));
                            }
                        }
                    }
                    cx.notify();
                    return;
                }
                if key == self.settings.shortcut_rescan {
                    if !self.loading && !self.scanning {
                        self.trigger_scan(cx);
                    }
                    return;
                }
                if key == self.settings.shortcut_settings {
                    self.clear_all_search_focus();
                    self.nav = NavSection::Settings;
                    cx.notify();
                    return;
                }
            }
            match key.to_ascii_lowercase().as_str() {
                "a" if self.active_text_slot().is_some() => {
                    if self.select_all_active_input(cx) {
                        cx.stop_propagation();
                    }
                    return;
                }
                "c" if self.active_text_slot().is_some() => {
                    if self.copy_active_input(cx) {
                        cx.stop_propagation();
                    }
                    return;
                }
                "x" if self.active_text_slot().is_some() => {
                    if self.cut_active_input(window, cx) {
                        cx.stop_propagation();
                    }
                    return;
                }
                "v" if self.active_text_slot().is_some() => {
                    if self.paste_into_active_input(window, cx) {
                        cx.stop_propagation();
                    }
                    return;
                }
                "1" if self.settings.shortcuts_enabled => {
                    self.clear_all_search_focus();
                    self.nav = NavSection::Apps;
                    cx.notify();
                    return;
                }
                "2" if self.settings.shortcuts_enabled => {
                    self.clear_all_search_focus();
                    self.nav = NavSection::Discover;
                    if self.discover_results.is_empty() && !self.discover_loading {
                        self.trigger_discover_search(cx);
                    }
                    cx.notify();
                    return;
                }
                "3" if self.settings.shortcuts_enabled => {
                    self.clear_all_search_focus();
                    self.nav = NavSection::Updates;
                    cx.notify();
                    return;
                }
                "4" if self.settings.shortcuts_enabled => {
                    self.clear_all_search_focus();
                    self.nav = NavSection::Cleanup;
                    cx.notify();
                    return;
                }
                "5" if self.settings.shortcuts_enabled => {
                    self.clear_all_search_focus();
                    self.nav = NavSection::Startup;
                    cx.notify();
                    return;
                }
                "6" if self.settings.shortcuts_enabled => {
                    self.clear_all_search_focus();
                    self.nav = NavSection::Runtime;
                    self.refresh_runtime_now(true, cx);
                    cx.notify();
                    return;
                }
                "7" if self.settings.shortcuts_enabled => {
                    self.clear_all_search_focus();
                    self.nav = NavSection::History;
                    cx.notify();
                    return;
                }
                _ => {}
            }
        }

        // 统一处理当前激活输入框的导航、Shift/Option/Cmd 选区与删除键
        if self.active_text_slot().is_some() {
            if self.active_marked_range().is_some() {
                return;
            }
            if self.handle_active_text_edit_key(event, window, cx) {
                return;
            }
        }

        // 搜索框内的 Esc / Enter 处理
        if self.search_focused && self.nav == NavSection::Apps {
            match key {
                "escape" => {
                    if !self.search_query.is_empty() {
                        self.search_query.clear();
                        self.search_cursor = 0;
                        self.clear_text_selection();
                    } else {
                        self.search_focused = false;
                    }
                    cx.notify();
                    return;
                }
                "enter" | "return" => {
                    self.search_focused = false;
                    self.clear_text_selection();
                    cx.notify();
                    return;
                }
                _ => {}
            }
        }

        // 发现软件页搜索框按键（回车搜索、Esc 清空）
        if self.nav == NavSection::Discover
            && self.roadmap.discover_tab == DiscoverSubTab::Catalog
            && self.discover_focused
        {
            match key {
                "enter" | "return" => {
                    self.clear_text_selection();
                    self.trigger_discover_search(cx);
                    return;
                }
                "escape" => {
                    self.clear_text_selection();
                    if !self.discover_query.is_empty() {
                        self.discover_query.clear();
                        self.discover_cursor = 0;
                        self.trigger_discover_search(cx);
                    } else {
                        self.discover_focused = false;
                        cx.notify();
                    }
                    return;
                }
                _ => {}
            }
        }

        // 内联搜索框 Esc / Enter 处理（扩展与插件 / BTM 后台许可 / Homebrew 控制台 / 运行监控）
        if let Some(kind) = self.active_inline_search_kind() {
            match key {
                "escape" => {
                    self.clear_text_selection();
                    let field = self.inline_search_field_mut(kind);
                    if !field.query.is_empty() {
                        field.clear();
                        window.notify_text_input_changed(&self.focus_handle);
                    } else {
                        field.focused = false;
                    }
                    cx.notify();
                    return;
                }
                "enter" | "return" => {
                    self.clear_text_selection();
                    self.inline_search_field_mut(kind).focused = false;
                    cx.notify();
                    return;
                }
                _ => {}
            }
        }

        // 应用列表上下方向键快速切换
        if self.settings.shortcuts_enabled
            && self.nav == NavSection::Apps
            && (key == "up" || key == "down")
        {
            let list = self.filtered_apps();
            if !list.is_empty() {
                // 当前无显式命中项时（例如刚卸载软件或搜索词过滤后），按 ↑/↓ 先定位到过滤结果首项
                let next_idx = match self
                    .selected_app_id
                    .and_then(|id| list.iter().position(|a| a.id == id))
                {
                    Some(cur_idx) if key == "down" => (cur_idx + 1).min(list.len() - 1),
                    Some(cur_idx) => cur_idx.saturating_sub(1),
                    None => 0,
                };
                self.selected_app_id = Some(list[next_idx].id);
                cx.notify();
            }
        }
    }
}

pub(crate) fn clamp_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

impl AppCycleView {
    /// 统一处理所有激活输入框的导航、选区（`Shift`/`Option`/`Cmd` 组合）与退格/删除键。
    pub(crate) fn handle_active_text_edit_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(slot) = self.active_text_slot() else {
            return false;
        };
        if self.active_marked_range().is_some() {
            return false;
        }
        let mods = event.keystroke.modifiers;
        if mods.control {
            return false;
        }
        let key = event.keystroke.key.as_str();
        let extend = mods.shift;
        let word = mods.alt && !mods.platform;
        let line = mods.platform && !mods.alt;
        let is_password = slot == ActiveTextSlot::SudoPassword;

        let mut sel = self.selection_for_slot(slot);
        let (q, cur, marked, _) = self.active_input_mut();
        let mutated = match key {
            "left" => {
                move_left(q, &mut sel, extend, word, line);
                false
            }
            "right" => {
                move_right(q, &mut sel, extend, word, line);
                false
            }
            "home" => {
                move_home(q, &mut sel, extend);
                false
            }
            "end" => {
                move_end(q, &mut sel, extend);
                false
            }
            "backspace" => delete_backward(q, &mut sel, word, line, is_password),
            "delete" => delete_forward(q, &mut sel, word, is_password),
            _ => return false,
        };
        *cur = sel.head;
        *marked = None;
        self.text_selection_anchor = if sel.is_empty() {
            None
        } else {
            Some((slot, sel.anchor))
        };
        if mutated {
            if slot == ActiveTextSlot::CommandPalette {
                self.command_selected = 0;
            }
            window.notify_text_input_changed(&self.focus_handle);
        }
        cx.stop_propagation();
        cx.notify();
        true
    }

    pub(crate) fn active_inline_search_kind(&self) -> Option<InlineSearchKind> {
        if self.nav == NavSection::Startup
            && self.roadmap.startup_tab == StartupSubTab::Extensions
            && self.roadmap.extensions_search.focused
        {
            Some(InlineSearchKind::Extensions)
        } else if self.nav == NavSection::Startup
            && self.roadmap.startup_tab == StartupSubTab::Btm
            && self.roadmap.btm_search.focused
        {
            Some(InlineSearchKind::Btm)
        } else if self.nav == NavSection::Discover
            && self.roadmap.discover_tab == DiscoverSubTab::BrewHub
            && self.roadmap.brew_hub.search.focused
        {
            Some(InlineSearchKind::BrewHub)
        } else if self.nav == NavSection::Runtime && self.runtime.search.focused {
            Some(InlineSearchKind::Runtime)
        } else {
            None
        }
    }

    pub(crate) fn inline_search_field(&self, kind: InlineSearchKind) -> &TextInputField {
        match kind {
            InlineSearchKind::Extensions => &self.roadmap.extensions_search,
            InlineSearchKind::Btm => &self.roadmap.btm_search,
            InlineSearchKind::BrewHub => &self.roadmap.brew_hub.search,
            InlineSearchKind::Runtime => &self.runtime.search,
        }
    }

    pub(crate) fn inline_search_field_mut(
        &mut self,
        kind: InlineSearchKind,
    ) -> &mut TextInputField {
        match kind {
            InlineSearchKind::Extensions => &mut self.roadmap.extensions_search,
            InlineSearchKind::Btm => &mut self.roadmap.btm_search,
            InlineSearchKind::BrewHub => &mut self.roadmap.brew_hub.search,
            InlineSearchKind::Runtime => &mut self.runtime.search,
        }
    }

    pub(crate) fn clear_all_search_focus(&mut self) {
        self.search_focused = false;
        self.search_marked_range = None;
        self.text_selection_anchor = None;
        self.dragging_text_slot = None;
        self.discover_focused = false;
        self.discover_marked_range = None;
        self.roadmap.extensions_search.focused = false;
        self.roadmap.extensions_search.marked_range = None;
        self.roadmap.btm_search.focused = false;
        self.roadmap.btm_search.marked_range = None;
        self.roadmap.brew_hub.search.focused = false;
        self.roadmap.brew_hub.search.marked_range = None;
        self.runtime.search.focused = false;
        self.runtime.search.marked_range = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::residuals::reset::ResetCategory;

    #[test]
    fn dismiss_reset_modal_if_idle_clears_state_unless_busy() {
        let mut app_id = Some(42);
        let mut state = ResetModalUiState {
            app_id: Some(42),
            selected_categories: [ResetCategory::CachesAndLogs].into_iter().collect(),
            backup_before_reset: true,
            busy: true,
        };
        assert!(!dismiss_reset_modal_if_idle(&mut app_id, &mut state));
        assert_eq!(app_id, Some(42));
        assert_eq!(state.app_id, Some(42));

        state.busy = false;
        assert!(dismiss_reset_modal_if_idle(&mut app_id, &mut state));
        assert_eq!(app_id, None);
        assert_eq!(state.app_id, None);
        assert!(state.selected_categories.is_empty());
        assert!(!state.backup_before_reset);
    }
}
