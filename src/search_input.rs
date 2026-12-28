use gpui::{Context, KeyDownEvent, Window};

use crate::app_view::{AppCycleView, NavSection};
use crate::i18n::{apps as t, current_locale};
use crate::search_ime::ActiveTextSlot;
use crate::views::roadmap_state::{
    DiscoverSubTab, InlineSearchKind, StartupSubTab, TextInputField,
};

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
            self.handle_sudo_modal_key(key, cmd, window, cx);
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
            if self.modal.take().is_some()
                || std::mem::take(&mut self.cleanup_modal_open)
                || std::mem::take(&mut self.confirm_disable_trash_open)
                || std::mem::take(&mut self.shortcuts_modal_open)
                || self.startup_delete_confirm.take().is_some()
                || self.reset_confirm_app_id.take().is_some()
                || self.roadmap.pending_confirm.take().is_some()
            {
                cx.notify();
                return;
            }
            if self.roadmap.migration.open && !self.roadmap.migration.installing {
                self.roadmap.migration.open = false;
                cx.notify();
                return;
            }
        }
        if self.custom_source_modal.is_some() {
            self.handle_custom_source_modal_key(key, cmd, window, cx);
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
            match key {
                "escape" => {
                    self.command_palette_open = false;
                    self.command_query.clear();
                    self.command_cursor = 0;
                    self.command_marked_range = None;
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
                "backspace"
                    if self.command_cursor > 0
                        || self.is_slot_selected_all(ActiveTextSlot::CommandPalette) =>
                {
                    if self.is_slot_selected_all(ActiveTextSlot::CommandPalette) {
                        self.command_query.clear();
                        self.command_cursor = 0;
                        self.clear_text_selection();
                    } else {
                        let cur = clamp_char_boundary(&self.command_query, self.command_cursor);
                        let prev = self.command_query[..cur]
                            .chars()
                            .last()
                            .map(|c| c.len_utf8())
                            .unwrap_or(0);
                        let start = cur.saturating_sub(prev);
                        self.command_query.replace_range(start..cur, "");
                        self.command_cursor = start;
                    }
                    self.command_selected = 0;
                    window.notify_text_input_changed(&self.focus_handle);
                    cx.notify();
                }
                "delete" if self.is_slot_selected_all(ActiveTextSlot::CommandPalette) => {
                    self.command_query.clear();
                    self.command_cursor = 0;
                    self.command_selected = 0;
                    self.clear_text_selection();
                    window.notify_text_input_changed(&self.focus_handle);
                    cx.notify();
                }
                "left" | "home" if self.is_slot_selected_all(ActiveTextSlot::CommandPalette) => {
                    self.command_cursor = 0;
                    self.clear_text_selection();
                    cx.notify();
                }
                "right" | "end" if self.is_slot_selected_all(ActiveTextSlot::CommandPalette) => {
                    self.command_cursor = self.command_query.len();
                    self.clear_text_selection();
                    cx.notify();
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
                                self.selected_all_slot =
                                    Some(ActiveTextSlot::Inline(InlineSearchKind::Runtime));
                            }
                        }
                        NavSection::Discover
                            if self.roadmap.discover_tab == DiscoverSubTab::Catalog =>
                        {
                            self.discover_focused = true;
                            self.discover_cursor = self.discover_query.len();
                            if !self.discover_query.is_empty() {
                                self.selected_all_slot = Some(ActiveTextSlot::DiscoverCatalog);
                            }
                        }
                        NavSection::Discover => {
                            self.roadmap.brew_hub.search.focus_end();
                            if !self.roadmap.brew_hub.search.query.is_empty() {
                                self.selected_all_slot =
                                    Some(ActiveTextSlot::Inline(InlineSearchKind::BrewHub));
                            }
                        }
                        NavSection::Startup
                            if self.roadmap.startup_tab == StartupSubTab::Extensions =>
                        {
                            self.roadmap.extensions_search.focus_end();
                            if !self.roadmap.extensions_search.query.is_empty() {
                                self.selected_all_slot =
                                    Some(ActiveTextSlot::Inline(InlineSearchKind::Extensions));
                            }
                        }
                        NavSection::Startup if self.roadmap.startup_tab == StartupSubTab::Btm => {
                            self.roadmap.btm_search.focus_end();
                            if !self.roadmap.btm_search.query.is_empty() {
                                self.selected_all_slot =
                                    Some(ActiveTextSlot::Inline(InlineSearchKind::Btm));
                            }
                        }
                        _ => {
                            self.nav = NavSection::Apps;
                            self.search_focused = true;
                            self.search_cursor = self.search_query.len();
                            if !self.search_query.is_empty() {
                                self.selected_all_slot = Some(ActiveTextSlot::AppsSearch);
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

        // 中文/日文等输入法预编辑期间，不抢占方向键、退格或回车
        if self.search_focused && self.nav == NavSection::Apps && self.search_marked_range.is_some()
        {
            return;
        }

        // 搜索框内的导航与编辑键
        if self.search_focused && self.nav == NavSection::Apps {
            let sel_all = self.is_slot_selected_all(ActiveTextSlot::AppsSearch);
            if let Some(mutated) = edit_single_line_key(
                &mut self.search_query,
                &mut self.search_cursor,
                sel_all,
                key,
            ) {
                self.clear_text_selection();
                if mutated {
                    window.notify_text_input_changed(&self.focus_handle);
                }
                cx.notify();
                return;
            }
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

        // 发现软件页搜索框按键（回车搜索、退格/删除、方向导航、Esc 清空）
        if self.nav == NavSection::Discover
            && self.roadmap.discover_tab == DiscoverSubTab::Catalog
            && self.discover_focused
        {
            if self.discover_marked_range.is_some() {
                return;
            }
            let sel_all = self.is_slot_selected_all(ActiveTextSlot::DiscoverCatalog);
            if let Some(mutated) = edit_single_line_key(
                &mut self.discover_query,
                &mut self.discover_cursor,
                sel_all,
                key,
            ) {
                self.clear_text_selection();
                if mutated {
                    window.notify_text_input_changed(&self.focus_handle);
                }
                cx.notify();
                return;
            }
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

        // 内联搜索框统一按键处理（扩展与插件 / BTM 后台许可 / Homebrew 控制台 / 运行监控）
        if let Some(kind) = self.active_inline_search_kind() {
            let sel_all = self.is_slot_selected_all(ActiveTextSlot::Inline(kind));
            if self.inline_search_field(kind).marked_range.is_some() {
                return;
            }
            match key {
                "left" => {
                    if sel_all {
                        self.inline_search_field_mut(kind).move_home();
                        self.clear_text_selection();
                        cx.notify();
                    } else if self.inline_search_field_mut(kind).move_left() {
                        cx.notify();
                    }
                    return;
                }
                "right" => {
                    if sel_all {
                        self.inline_search_field_mut(kind).move_end();
                        self.clear_text_selection();
                        cx.notify();
                    } else if self.inline_search_field_mut(kind).move_right() {
                        cx.notify();
                    }
                    return;
                }
                "home" => {
                    self.clear_text_selection();
                    if self.inline_search_field_mut(kind).move_home() || sel_all {
                        cx.notify();
                    }
                    return;
                }
                "end" => {
                    self.clear_text_selection();
                    if self.inline_search_field_mut(kind).move_end() || sel_all {
                        cx.notify();
                    }
                    return;
                }
                "backspace" => {
                    let changed = if sel_all {
                        self.inline_search_field_mut(kind).clear();
                        self.clear_text_selection();
                        true
                    } else {
                        self.inline_search_field_mut(kind).backspace()
                    };
                    if changed {
                        window.notify_text_input_changed(&self.focus_handle);
                        cx.notify();
                    }
                    return;
                }
                "delete" => {
                    let changed = if sel_all {
                        self.inline_search_field_mut(kind).clear();
                        self.clear_text_selection();
                        true
                    } else {
                        self.inline_search_field_mut(kind).delete_forward()
                    };
                    if changed {
                        window.notify_text_input_changed(&self.focus_handle);
                        cx.notify();
                    }
                    return;
                }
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

/// 统一处理单行输入框的光标导航与退格/前删（返回 `Some(true)` 表示文本已变更，`Some(false)` 表示仅光标/选区变更）。
fn edit_single_line_key(
    text: &mut String,
    cursor: &mut usize,
    sel_all: bool,
    key: &str,
) -> Option<bool> {
    match key {
        "left" => {
            if sel_all {
                *cursor = 0;
            } else if *cursor > 0 {
                let cur = clamp_char_boundary(text, *cursor);
                let prev = text[..cur]
                    .chars()
                    .last()
                    .map(|c| c.len_utf8())
                    .unwrap_or(0);
                *cursor = cur.saturating_sub(prev);
            }
            Some(false)
        }
        "right" => {
            if sel_all {
                *cursor = text.len();
            } else if *cursor < text.len() {
                let cur = clamp_char_boundary(text, *cursor);
                let next = text[cur..]
                    .chars()
                    .next()
                    .map(|c| c.len_utf8())
                    .unwrap_or(0);
                *cursor = cur + next;
            }
            Some(false)
        }
        "home" => {
            *cursor = 0;
            Some(false)
        }
        "end" => {
            *cursor = text.len();
            Some(false)
        }
        "backspace" => {
            if sel_all {
                text.clear();
                *cursor = 0;
                Some(true)
            } else if *cursor > 0 {
                let cur = clamp_char_boundary(text, *cursor);
                let prev = text[..cur]
                    .chars()
                    .last()
                    .map(|c| c.len_utf8())
                    .unwrap_or(0);
                let start = cur.saturating_sub(prev);
                text.replace_range(start..cur, "");
                *cursor = start;
                Some(true)
            } else {
                Some(false)
            }
        }
        "delete" => {
            if sel_all {
                text.clear();
                *cursor = 0;
                Some(true)
            } else if *cursor < text.len() {
                let cur = clamp_char_boundary(text, *cursor);
                let next = text[cur..]
                    .chars()
                    .next()
                    .map(|c| c.len_utf8())
                    .unwrap_or(0);
                text.replace_range(cur..cur + next, "");
                *cursor = cur;
                Some(true)
            } else {
                Some(false)
            }
        }
        _ => None,
    }
}

impl AppCycleView {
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
        self.selected_all_slot = None;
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
