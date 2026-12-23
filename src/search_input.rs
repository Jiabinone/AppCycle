use std::ops::Range;

use appcycle_core::process::{copy_to_clipboard, read_from_clipboard};
use gpui::{
    Bounds, Context, EntityInputHandler, KeyDownEvent, Pixels, Point, UTF16Selection, Window, px,
};

use crate::app_view::{AppCycleView, NavSection};

impl AppCycleView {
    pub(crate) fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let cmd = event.keystroke.modifiers.platform;

        if self.modal.is_some() && key == "escape" {
            self.modal = None;
            cx.notify();
            return;
        }
        if self.cleanup_modal_open && key == "escape" {
            self.cleanup_modal_open = false;
            cx.notify();
            return;
        }
        if self.confirm_disable_trash_open && key == "escape" {
            self.confirm_disable_trash_open = false;
            cx.notify();
            return;
        }
        if self.shortcuts_modal_open && key == "escape" {
            self.shortcuts_modal_open = false;
            cx.notify();
            return;
        }
        if self.startup_delete_confirm.is_some() && key == "escape" {
            self.startup_delete_confirm = None;
            cx.notify();
            return;
        }
        if self.reset_confirm_app_id.is_some() && key == "escape" {
            self.reset_confirm_app_id = None;
            cx.notify();
            return;
        }
        if self.custom_source_modal.is_some() {
            self.handle_custom_source_modal_key(key, cmd, cx);
            return;
        }
        if self.command_palette_open {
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
                "backspace" if self.command_cursor > 0 => {
                    let prev = self.command_query[..self.command_cursor]
                        .chars()
                        .last()
                        .map(|c| c.len_utf8())
                        .unwrap_or(0);
                    let start = self.command_cursor - prev;
                    self.command_query
                        .replace_range(start..self.command_cursor, "");
                    self.command_cursor = start;
                    self.command_selected = 0;
                    cx.notify();
                }
                _ => {}
            }
            return;
        }

        // 录制自定义快捷键模式：捕获 ⌘ + 单字符（按 Esc 取消，自动拦截保留冲突键）
        if let Some(slot) = self.recording_shortcut {
            if key == "escape" {
                self.recording_shortcut = None;
                self.set_toast("已取消快捷键录制", cx);
                return;
            }
            if cmd && key.chars().count() == 1 {
                let reserved = [
                    "1", "2", "3", "4", "5", "/", "k", "a", "c", "x", "v", "w", "q",
                ];
                if reserved.contains(&key) {
                    self.set_toast(
                        format!("⌘{} 为系统/保留键位，请换一个键", key.to_uppercase()),
                        cx,
                    );
                    return;
                }
                let conflict = (slot != "search" && self.settings.shortcut_search == key)
                    || (slot != "rescan" && self.settings.shortcut_rescan == key)
                    || (slot != "settings" && self.settings.shortcut_settings == key);
                if conflict {
                    self.set_toast(format!("⌘{} 已被其他动作占用", key.to_uppercase()), cx);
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
                self.set_toast(format!("已更新快捷键为 ⌘{}", key.to_uppercase()), cx);
                return;
            }
            return;
        }

        // macOS 全局效率快捷键（⌘/ 随时呼出速查浮层，⌘W 与点红叉一致：常驻模式下隐藏窗口保留托盘）
        if cmd {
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
                    self.nav = NavSection::Apps;
                    self.search_focused = true;
                    self.search_selected_all = !self.search_query.is_empty();
                    self.search_cursor = self.search_query.len();
                    cx.notify();
                    return;
                }
                if key == self.settings.shortcut_rescan {
                    if !self.loading {
                        self.trigger_scan(cx);
                    }
                    return;
                }
                if key == self.settings.shortcut_settings {
                    self.nav = NavSection::Settings;
                    self.search_focused = false;
                    self.search_marked_range = None;
                    self.search_selected_all = false;
                    cx.notify();
                    return;
                }
            }
            match key {
                "a" if self.search_focused && self.nav == NavSection::Apps => {
                    if !self.search_query.is_empty() {
                        self.search_selected_all = true;
                        self.search_cursor = self.search_query.len();
                        cx.notify();
                    }
                    return;
                }
                "c" if self.search_focused && self.nav == NavSection::Apps => {
                    if !self.search_query.is_empty() {
                        let _ = copy_to_clipboard(&self.search_query);
                    }
                    return;
                }
                "x" if self.search_focused && self.nav == NavSection::Apps => {
                    if !self.search_query.is_empty() {
                        let _ = copy_to_clipboard(&self.search_query);
                        self.search_query.clear();
                        self.search_cursor = 0;
                        self.search_marked_range = None;
                        self.search_selected_all = false;
                        cx.notify();
                    }
                    return;
                }
                "v" if self.search_focused && self.nav == NavSection::Apps => {
                    if let Some(text) = read_from_clipboard() {
                        let cleaned = text.replace(['\r', '\n'], " ");
                        self.insert_search_text(&cleaned);
                        cx.notify();
                    }
                    return;
                }
                "1" if self.settings.shortcuts_enabled => {
                    self.nav = NavSection::Apps;
                    cx.notify();
                    return;
                }
                "2" if self.settings.shortcuts_enabled => {
                    self.nav = NavSection::Updates;
                    cx.notify();
                    return;
                }
                "3" if self.settings.shortcuts_enabled => {
                    self.nav = NavSection::Cleanup;
                    cx.notify();
                    return;
                }
                "4" if self.settings.shortcuts_enabled => {
                    self.nav = NavSection::Startup;
                    cx.notify();
                    return;
                }
                "5" if self.settings.shortcuts_enabled => {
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
            match key {
                "left" => {
                    if self.search_selected_all {
                        self.search_cursor = 0;
                        self.search_selected_all = false;
                    } else if self.search_cursor > 0 {
                        let prev = self.search_query[..self.search_cursor]
                            .chars()
                            .last()
                            .map(|c| c.len_utf8())
                            .unwrap_or(0);
                        self.search_cursor -= prev;
                    }
                    cx.notify();
                    return;
                }
                "right" => {
                    if self.search_selected_all {
                        self.search_cursor = self.search_query.len();
                        self.search_selected_all = false;
                    } else if self.search_cursor < self.search_query.len() {
                        let next = self.search_query[self.search_cursor..]
                            .chars()
                            .next()
                            .map(|c| c.len_utf8())
                            .unwrap_or(0);
                        self.search_cursor += next;
                    }
                    cx.notify();
                    return;
                }
                "home" => {
                    self.search_cursor = 0;
                    self.search_selected_all = false;
                    cx.notify();
                    return;
                }
                "end" => {
                    self.search_cursor = self.search_query.len();
                    self.search_selected_all = false;
                    cx.notify();
                    return;
                }
                "backspace" => {
                    if self.search_selected_all {
                        self.search_query.clear();
                        self.search_cursor = 0;
                        self.search_selected_all = false;
                    } else if self.search_cursor > 0 {
                        let prev = self.search_query[..self.search_cursor]
                            .chars()
                            .last()
                            .map(|c| c.len_utf8())
                            .unwrap_or(0);
                        let start = self.search_cursor - prev;
                        self.search_query
                            .replace_range(start..self.search_cursor, "");
                        self.search_cursor = start;
                    }
                    cx.notify();
                    return;
                }
                "delete" => {
                    if self.search_selected_all {
                        self.search_query.clear();
                        self.search_cursor = 0;
                        self.search_selected_all = false;
                    } else if self.search_cursor < self.search_query.len() {
                        let next = self.search_query[self.search_cursor..]
                            .chars()
                            .next()
                            .map(|c| c.len_utf8())
                            .unwrap_or(0);
                        self.search_query
                            .replace_range(self.search_cursor..self.search_cursor + next, "");
                    }
                    cx.notify();
                    return;
                }
                "escape" => {
                    if !self.search_query.is_empty() {
                        self.search_query.clear();
                        self.search_cursor = 0;
                        self.search_selected_all = false;
                    } else {
                        self.search_focused = false;
                    }
                    cx.notify();
                    return;
                }
                "enter" | "return" => {
                    self.search_focused = false;
                    self.search_selected_all = false;
                    cx.notify();
                    return;
                }
                _ => {}
            }
        }

        // 发现软件页搜索框按键（回车搜索、退格删除、Esc 清空）
        if self.nav == NavSection::Discover && self.discover_focused {
            if self.discover_marked_range.is_some() {
                return;
            }
            match key {
                "backspace" if self.discover_cursor > 0 => {
                    let prev = self.discover_query[..self.discover_cursor]
                        .chars()
                        .last()
                        .map(|c| c.len_utf8())
                        .unwrap_or(0);
                    let start = self.discover_cursor - prev;
                    self.discover_query
                        .replace_range(start..self.discover_cursor, "");
                    self.discover_cursor = start;
                    cx.notify();
                    return;
                }
                "enter" | "return" => {
                    self.trigger_discover_search(cx);
                    return;
                }
                "escape" => {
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

        // 应用列表上下方向键快速切换
        if self.nav == NavSection::Apps && (key == "up" || key == "down") {
            let list = self.filtered_apps();
            if !list.is_empty() {
                let cur_idx = self
                    .selected_app_id
                    .and_then(|id| list.iter().position(|a| a.id == id))
                    .unwrap_or(0);
                let next_idx = if key == "down" {
                    (cur_idx + 1).min(list.len() - 1)
                } else {
                    cur_idx.saturating_sub(1)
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

fn utf16_offset_to_utf8(s: &str, utf16_off: usize) -> usize {
    let mut u16_acc = 0usize;
    for (byte_idx, ch) in s.char_indices() {
        let ch_u16 = ch.len_utf16();
        if u16_acc + ch_u16 > utf16_off {
            return byte_idx;
        }
        u16_acc += ch_u16;
    }
    s.len()
}

fn utf8_offset_to_utf16(s: &str, utf8_off: usize) -> usize {
    let clamped = clamp_char_boundary(s, utf8_off);
    s[..clamped].encode_utf16().count()
}

fn utf16_range_to_utf8(s: &str, range: Range<usize>) -> Range<usize> {
    let start = utf16_offset_to_utf8(s, range.start);
    let end = utf16_offset_to_utf8(s, range.end).max(start);
    start..end
}

fn utf8_range_to_utf16(s: &str, range: Range<usize>) -> Range<usize> {
    let start = utf8_offset_to_utf16(s, range.start);
    let end = utf8_offset_to_utf16(s, range.end).max(start);
    start..end
}

impl AppCycleView {
    fn active_query(&self) -> &str {
        if let Some(f) = self
            .custom_source_modal
            .as_ref()
            .and_then(|m| m.form.as_ref())
        {
            f.active_text()
        } else if self.command_palette_open {
            &self.command_query
        } else if self.nav == NavSection::Discover && self.discover_focused {
            &self.discover_query
        } else {
            &self.search_query
        }
    }

    fn active_cursor(&self) -> usize {
        if let Some(f) = self
            .custom_source_modal
            .as_ref()
            .and_then(|m| m.form.as_ref())
        {
            f.cursor
        } else if self.command_palette_open {
            self.command_cursor
        } else if self.nav == NavSection::Discover && self.discover_focused {
            self.discover_cursor
        } else {
            self.search_cursor
        }
    }

    fn active_marked_range(&self) -> Option<&Range<usize>> {
        if let Some(f) = self
            .custom_source_modal
            .as_ref()
            .and_then(|m| m.form.as_ref())
        {
            f.marked_range.as_ref()
        } else if self.command_palette_open {
            self.command_marked_range.as_ref()
        } else if self.nav == NavSection::Discover && self.discover_focused {
            self.discover_marked_range.as_ref()
        } else {
            self.search_marked_range.as_ref()
        }
    }

    fn active_selected_utf8_range(&self) -> Range<usize> {
        if let Some(f) = self
            .custom_source_modal
            .as_ref()
            .and_then(|m| m.form.as_ref())
        {
            let cur = clamp_char_boundary(f.active_text(), f.cursor);
            cur..cur
        } else if self.command_palette_open {
            let cur = clamp_char_boundary(&self.command_query, self.command_cursor);
            cur..cur
        } else if self.nav == NavSection::Discover && self.discover_focused {
            let cur = clamp_char_boundary(&self.discover_query, self.discover_cursor);
            cur..cur
        } else {
            self.search_selected_utf8_range()
        }
    }

    fn active_input_mut(&mut self) -> (&mut String, &mut usize, &mut Option<Range<usize>>, u8) {
        if let Some(f) = self
            .custom_source_modal
            .as_mut()
            .and_then(|m| m.form.as_mut())
        {
            let text = match f.active_field {
                crate::views::custom_source_form::CustomSourceField::Name => &mut f.name,
                crate::views::custom_source_form::CustomSourceField::Desc => &mut f.desc,
                crate::views::custom_source_form::CustomSourceField::Version => &mut f.version,
                crate::views::custom_source_form::CustomSourceField::Url => &mut f.url,
                crate::views::custom_source_form::CustomSourceField::Cask => &mut f.cask,
            };
            (text, &mut f.cursor, &mut f.marked_range, 3)
        } else if self.command_palette_open {
            (
                &mut self.command_query,
                &mut self.command_cursor,
                &mut self.command_marked_range,
                1,
            )
        } else if self.nav == NavSection::Discover && self.discover_focused {
            (
                &mut self.discover_query,
                &mut self.discover_cursor,
                &mut self.discover_marked_range,
                2,
            )
        } else {
            (
                &mut self.search_query,
                &mut self.search_cursor,
                &mut self.search_marked_range,
                0,
            )
        }
    }

    fn search_selected_utf8_range(&self) -> Range<usize> {
        if self.search_selected_all {
            0..self.search_query.len()
        } else {
            let cur = clamp_char_boundary(&self.search_query, self.search_cursor);
            cur..cur
        }
    }

    fn insert_search_text(&mut self, text: &str) {
        let range = self
            .search_marked_range
            .take()
            .unwrap_or_else(|| self.search_selected_utf8_range());
        let start = clamp_char_boundary(&self.search_query, range.start);
        let end = clamp_char_boundary(&self.search_query, range.end).max(start);
        self.search_query.replace_range(start..end, text);
        self.search_cursor = start + text.len();
        self.search_selected_all = false;
    }
}

impl EntityInputHandler for AppCycleView {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let q = self.active_query();
        let range = utf16_range_to_utf8(q, range_utf16);
        adjusted_range.replace(utf8_range_to_utf16(q, range.clone()));
        Some(q[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let range = utf8_range_to_utf16(self.active_query(), self.active_selected_utf8_range());
        Some(UTF16Selection {
            range,
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        let q = self.active_query();
        self.active_marked_range()
            .map(|r| utf8_range_to_utf16(q, r.clone()))
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let (_, _, marked, _) = self.active_input_mut();
        *marked = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cleaned = new_text.replace(['\r', '\n'], "");
        let fallback = self.active_selected_utf8_range();
        let (q, cur, marked, kind) = self.active_input_mut();
        let range = range_utf16
            .map(|r| utf16_range_to_utf8(q, r))
            .or_else(|| marked.take())
            .unwrap_or(fallback);
        let start = clamp_char_boundary(q, range.start);
        let end = clamp_char_boundary(q, range.end).max(start);
        q.replace_range(start..end, &cleaned);
        *cur = start + cleaned.len();
        *marked = None;
        if kind == 1 {
            self.command_selected = 0;
        } else if kind == 0 {
            self.search_selected_all = false;
        }
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cleaned = new_text.replace(['\r', '\n'], "");
        let fallback = self.active_selected_utf8_range();
        let (q, cur, marked, kind) = self.active_input_mut();
        let range = range_utf16
            .map(|r| utf16_range_to_utf8(q, r))
            .or_else(|| marked.take())
            .unwrap_or(fallback);
        let start = clamp_char_boundary(q, range.start);
        let end = clamp_char_boundary(q, range.end).max(start);
        q.replace_range(start..end, &cleaned);
        if cleaned.is_empty() {
            *marked = None;
            *cur = start;
        } else {
            *marked = Some(start..start + cleaned.len());
            if let Some(sel) = new_selected_range_utf16 {
                let rel = utf16_range_to_utf8(&cleaned, sel);
                *cur = start + rel.end;
            } else {
                *cur = start + cleaned.len();
            }
        }
        if kind == 1 {
            self.command_selected = 0;
        } else if kind == 0 {
            self.search_selected_all = false;
        }
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        // 让 macOS 输入法候选词框精确贴合在当前输入框正下方
        Some(Bounds::new(
            Point::new(
                element_bounds.origin.x + px(28.0),
                element_bounds.origin.y + px(8.0),
            ),
            gpui::size(px(1.5), element_bounds.size.height - px(16.0)),
        ))
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(utf8_offset_to_utf16(
            self.active_query(),
            self.active_cursor(),
        ))
    }

    fn text_length_utf16(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        Some(self.active_query().encode_utf16().count())
    }

    fn accepts_text_input(&self, _window: &mut Window, _cx: &mut Context<Self>) -> bool {
        self.command_palette_open
            || (self.nav == NavSection::Discover && self.discover_focused)
            || (self.nav == NavSection::Apps && self.search_focused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clamp_char_boundary_utf8() {
        let s = "微信WeChat";
        assert_eq!(clamp_char_boundary(s, 0), 0);
        // '微' 占 3 字节，中间字节应回退到 0
        assert_eq!(clamp_char_boundary(s, 1), 0);
        assert_eq!(clamp_char_boundary(s, 2), 0);
        assert_eq!(clamp_char_boundary(s, 3), 3);
        assert_eq!(clamp_char_boundary(s, 999), s.len());
    }

    #[test]
    fn test_utf16_utf8_roundtrip_ascii_and_cjk() {
        let s = "1Pass应用";
        for (byte_idx, _) in s.char_indices() {
            let u16_off = utf8_offset_to_utf16(s, byte_idx);
            assert_eq!(utf16_offset_to_utf8(s, u16_off), byte_idx);
        }
        assert_eq!(
            utf16_offset_to_utf8(s, utf8_offset_to_utf16(s, s.len())),
            s.len()
        );
    }

    #[test]
    fn test_utf16_utf8_roundtrip_emoji() {
        let s = "🚀App✨";
        let r_u8 = 0..4; // '🚀' 占 4 字节 UTF-8，2 码元 UTF-16
        let r_u16 = utf8_range_to_utf16(s, r_u8.clone());
        assert_eq!(r_u16, 0..2);
        assert_eq!(utf16_range_to_utf8(s, r_u16), r_u8);
    }

    #[test]
    fn test_utf16_range_clamps_out_of_bounds() {
        let s = "abc";
        assert_eq!(utf16_range_to_utf8(s, 1..99), 1..3);
        assert_eq!(utf16_range_to_utf8(s, 5..10), 3..3);
    }
}
