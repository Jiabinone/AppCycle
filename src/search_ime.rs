use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window,
    px,
};

use crate::app_view::{AppCycleView, NavSection};
use crate::search_input::clamp_char_boundary;
use crate::views::roadmap_state::{DiscoverSubTab, InlineSearchKind};
use crate::{CopyText, CutText, PasteText, SelectAllText};

const MAX_SUDO_PASSWORD_BYTES: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ActiveTextSlot {
    SudoPassword,
    CustomForm,
    CommandPalette,
    Inline(InlineSearchKind),
    DiscoverCatalog,
    AppsSearch,
}

pub(crate) fn sanitize_paste_text(raw: &str, is_password: bool) -> String {
    if is_password {
        raw.chars().filter(|c| !matches!(c, '\r' | '\n')).collect()
    } else {
        raw.replace(['\r', '\n'], " ")
    }
}

pub(crate) fn apply_paste_to_buffer(
    buf: &mut String,
    cursor: &mut usize,
    marked_range: &mut Option<Range<usize>>,
    selected_range: Range<usize>,
    raw: &str,
    is_password: bool,
    max_bytes: Option<usize>,
) -> bool {
    let mut cleaned = sanitize_paste_text(raw, is_password);
    if cleaned.is_empty() {
        return false;
    }
    let range = marked_range.take().unwrap_or(selected_range);
    let start = clamp_char_boundary(buf, range.start);
    let end = clamp_char_boundary(buf, range.end).max(start);
    let removed_len = end.saturating_sub(start);
    if let Some(limit) = max_bytes
        && buf.len().saturating_sub(removed_len) + cleaned.len() > limit
    {
        if is_password {
            appcycle_core::brew_askpass::zeroize_secret(&mut cleaned);
        }
        return false;
    }
    buf.replace_range(start..end, &cleaned);
    *cursor = start + cleaned.len();
    if is_password {
        appcycle_core::brew_askpass::zeroize_secret(&mut cleaned);
    }
    true
}

pub(crate) fn utf16_offset_to_utf8(s: &str, utf16_off: usize) -> usize {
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

pub(crate) fn utf8_offset_to_utf16(s: &str, utf8_off: usize) -> usize {
    let clamped = clamp_char_boundary(s, utf8_off);
    s[..clamped].encode_utf16().count()
}

pub(crate) fn utf16_range_to_utf8(s: &str, range: Range<usize>) -> Range<usize> {
    let start = utf16_offset_to_utf8(s, range.start);
    let end = utf16_offset_to_utf8(s, range.end).max(start);
    start..end
}

pub(crate) fn utf8_range_to_utf16(s: &str, range: Range<usize>) -> Range<usize> {
    let start = utf8_offset_to_utf16(s, range.start);
    let end = utf8_offset_to_utf16(s, range.end).max(start);
    start..end
}

impl AppCycleView {
    /// 全局唯一的输入槽路由真相源：`active_input_ref`、`active_input_mut` 与 `accepts_text_input` 共享此分发。
    pub(crate) fn active_text_slot(&self) -> Option<ActiveTextSlot> {
        if self.sudo_modal.is_some() {
            Some(ActiveTextSlot::SudoPassword)
        } else if self.confirm_modal.is_some() {
            None
        } else if self
            .custom_source_modal
            .as_ref()
            .is_some_and(|m| m.form.is_some())
        {
            Some(ActiveTextSlot::CustomForm)
        } else if self.command_palette_open {
            Some(ActiveTextSlot::CommandPalette)
        } else if let Some(kind) = self.active_inline_search_kind() {
            Some(ActiveTextSlot::Inline(kind))
        } else if self.nav == NavSection::Discover
            && self.roadmap.discover_tab == DiscoverSubTab::Catalog
            && self.discover_focused
        {
            Some(ActiveTextSlot::DiscoverCatalog)
        } else if self.nav == NavSection::Apps && self.search_focused {
            Some(ActiveTextSlot::AppsSearch)
        } else {
            None
        }
    }

    fn active_input_ref(&self) -> (&str, usize, Option<&Range<usize>>) {
        match self.active_text_slot() {
            Some(ActiveTextSlot::SudoPassword) => {
                if let Some(m) = self.sudo_modal.as_ref() {
                    (&m.password, m.cursor, m.marked_range.as_ref())
                } else {
                    (
                        &self.search_query,
                        self.search_cursor,
                        self.search_marked_range.as_ref(),
                    )
                }
            }
            Some(ActiveTextSlot::CustomForm) => {
                if let Some(f) = self
                    .custom_source_modal
                    .as_ref()
                    .and_then(|m| m.form.as_ref())
                {
                    (f.active_text(), f.cursor, f.marked_range.as_ref())
                } else {
                    (
                        &self.search_query,
                        self.search_cursor,
                        self.search_marked_range.as_ref(),
                    )
                }
            }
            Some(ActiveTextSlot::CommandPalette) => (
                &self.command_query,
                self.command_cursor,
                self.command_marked_range.as_ref(),
            ),
            Some(ActiveTextSlot::Inline(kind)) => {
                let f = self.inline_search_field(kind);
                (&f.query, f.cursor, f.marked_range.as_ref())
            }
            Some(ActiveTextSlot::DiscoverCatalog) => (
                &self.discover_query,
                self.discover_cursor,
                self.discover_marked_range.as_ref(),
            ),
            Some(ActiveTextSlot::AppsSearch) | None => (
                &self.search_query,
                self.search_cursor,
                self.search_marked_range.as_ref(),
            ),
        }
    }

    fn active_query(&self) -> &str {
        self.active_input_ref().0
    }

    fn active_cursor(&self) -> usize {
        self.active_input_ref().1
    }

    fn active_marked_range(&self) -> Option<&Range<usize>> {
        self.active_input_ref().2
    }

    pub(crate) fn is_slot_selected_all(&self, slot: ActiveTextSlot) -> bool {
        self.selected_all_slot == Some(slot)
            && self.active_text_slot() == Some(slot)
            && !self.active_query().is_empty()
    }

    pub(crate) fn clear_text_selection(&mut self) {
        self.selected_all_slot = None;
    }

    fn active_selected_utf8_range(&self) -> Range<usize> {
        if let Some(slot) = self.active_text_slot()
            && self.is_slot_selected_all(slot)
        {
            let (q, _, _) = self.active_input_ref();
            return 0..q.len();
        }
        let (q, cur, _) = self.active_input_ref();
        let c = clamp_char_boundary(q, cur);
        c..c
    }

    fn active_input_mut(&mut self) -> (&mut String, &mut usize, &mut Option<Range<usize>>, u8) {
        match self.active_text_slot() {
            Some(ActiveTextSlot::SudoPassword) => {
                if let Some(m) = self.sudo_modal.as_mut() {
                    (&mut m.password, &mut m.cursor, &mut m.marked_range, 5)
                } else {
                    (
                        &mut self.search_query,
                        &mut self.search_cursor,
                        &mut self.search_marked_range,
                        0,
                    )
                }
            }
            Some(ActiveTextSlot::CustomForm) => {
                if let Some(f) = self
                    .custom_source_modal
                    .as_mut()
                    .and_then(|m| m.form.as_mut())
                {
                    let text = match f.active_field {
                        crate::views::custom_source_form::CustomSourceField::Name => &mut f.name,
                        crate::views::custom_source_form::CustomSourceField::Desc => &mut f.desc,
                        crate::views::custom_source_form::CustomSourceField::Version => {
                            &mut f.version
                        }
                        crate::views::custom_source_form::CustomSourceField::Url => &mut f.url,
                        crate::views::custom_source_form::CustomSourceField::Cask => &mut f.cask,
                    };
                    (text, &mut f.cursor, &mut f.marked_range, 3)
                } else {
                    (
                        &mut self.search_query,
                        &mut self.search_cursor,
                        &mut self.search_marked_range,
                        0,
                    )
                }
            }
            Some(ActiveTextSlot::CommandPalette) => (
                &mut self.command_query,
                &mut self.command_cursor,
                &mut self.command_marked_range,
                1,
            ),
            Some(ActiveTextSlot::Inline(kind)) => {
                let f = self.inline_search_field_mut(kind);
                (&mut f.query, &mut f.cursor, &mut f.marked_range, 4)
            }
            Some(ActiveTextSlot::DiscoverCatalog) => (
                &mut self.discover_query,
                &mut self.discover_cursor,
                &mut self.discover_marked_range,
                2,
            ),
            Some(ActiveTextSlot::AppsSearch) | None => (
                &mut self.search_query,
                &mut self.search_cursor,
                &mut self.search_marked_range,
                0,
            ),
        }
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
        // 只要管理员密码框激活，无条件向第三方 IME / 辅助功能接口返回掩码字符，杜绝明文外泄
        let mask_secret = self.sudo_modal.is_some();
        let q = self.active_query();
        let range = utf16_range_to_utf8(q, range_utf16);
        adjusted_range.replace(utf8_range_to_utf16(q, range.clone()));
        if mask_secret {
            let masked: String = q[range]
                .chars()
                .flat_map(|c| std::iter::repeat_n('•', c.len_utf16()))
                .collect();
            Some(masked)
        } else {
            Some(q[range].to_string())
        }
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
        let mut cleaned = new_text.replace(['\r', '\n'], "");
        let fallback = self.active_selected_utf8_range();
        let (q, cur, marked, kind) = self.active_input_mut();
        let range = range_utf16
            .map(|r| utf16_range_to_utf8(q, r))
            .or_else(|| marked.take())
            .unwrap_or(fallback);
        let start = clamp_char_boundary(q, range.start);
        let end = clamp_char_boundary(q, range.end).max(start);
        let removed_len = end.saturating_sub(start);
        if kind == 5 && q.len().saturating_sub(removed_len) + cleaned.len() > 256 {
            appcycle_core::brew_askpass::zeroize_secret(&mut cleaned);
            return;
        }
        q.replace_range(start..end, &cleaned);
        *cur = start + cleaned.len();
        *marked = None;
        if kind == 5 {
            appcycle_core::brew_askpass::zeroize_secret(&mut cleaned);
        } else if kind == 1 {
            self.command_selected = 0;
        }
        self.selected_all_slot = None;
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
        let mut cleaned = new_text.replace(['\r', '\n'], "");
        let fallback = self.active_selected_utf8_range();
        let (q, cur, marked, kind) = self.active_input_mut();
        let range = range_utf16
            .map(|r| utf16_range_to_utf8(q, r))
            .or_else(|| marked.take())
            .unwrap_or(fallback);
        let start = clamp_char_boundary(q, range.start);
        let end = clamp_char_boundary(q, range.end).max(start);
        let removed_len = end.saturating_sub(start);
        if kind == 5 && q.len().saturating_sub(removed_len) + cleaned.len() > 256 {
            appcycle_core::brew_askpass::zeroize_secret(&mut cleaned);
            return;
        }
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
        if kind == 5 {
            appcycle_core::brew_askpass::zeroize_secret(&mut cleaned);
        } else if kind == 1 {
            self.command_selected = 0;
        }
        self.selected_all_slot = None;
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
        self.active_text_slot().is_some()
    }
}

impl AppCycleView {
    /// 读取系统剪贴板文本：优先使用 GPUI 原生 `NSPasteboard`（UTF-8 无子进程），为空时兜底 `LC_CTYPE=UTF-8 pbpaste`。
    pub(crate) fn read_clipboard_text(cx: &App) -> Option<String> {
        cx.read_from_clipboard()
            .and_then(|item| item.text())
            .filter(|s| !s.is_empty())
            .or_else(|| appcycle_core::process::read_from_clipboard().filter(|s| !s.is_empty()))
    }

    pub(crate) fn write_clipboard_text(text: &str, cx: &mut App) {
        cx.write_to_clipboard(ClipboardItem::new_string(text.to_string()));
    }

    pub(crate) fn paste_into_active_input(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(slot) = self.active_text_slot() else {
            return false;
        };
        let Some(mut clip) = Self::read_clipboard_text(cx) else {
            return false;
        };
        let is_password = slot == ActiveTextSlot::SudoPassword;
        let max_bytes = is_password.then_some(MAX_SUDO_PASSWORD_BYTES);
        let selected = self.active_selected_utf8_range();
        let (q, cur, marked, _) = self.active_input_mut();
        let changed =
            apply_paste_to_buffer(q, cur, marked, selected, &clip, is_password, max_bytes);
        if is_password {
            appcycle_core::brew_askpass::zeroize_secret(&mut clip);
        }
        if !changed {
            return false;
        }
        if slot == ActiveTextSlot::CommandPalette {
            self.command_selected = 0;
        }
        self.selected_all_slot = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
        true
    }

    pub(crate) fn copy_active_input(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(slot) = self.active_text_slot() else {
            return false;
        };
        if slot == ActiveTextSlot::SudoPassword {
            return false;
        }
        let text = self.active_query().to_string();
        if text.is_empty() {
            return false;
        }
        Self::write_clipboard_text(&text, cx);
        true
    }

    pub(crate) fn cut_active_input(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(slot) = self.active_text_slot() else {
            return false;
        };
        if slot == ActiveTextSlot::SudoPassword {
            return false;
        }
        let text = self.active_query().to_string();
        if text.is_empty() {
            return false;
        }
        Self::write_clipboard_text(&text, cx);
        let (q, cur, marked, _) = self.active_input_mut();
        q.clear();
        *cur = 0;
        *marked = None;
        if slot == ActiveTextSlot::CommandPalette {
            self.command_selected = 0;
        }
        self.selected_all_slot = None;
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
        true
    }

    pub(crate) fn select_all_active_input(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(slot) = self.active_text_slot() else {
            return false;
        };
        let (q, cur, marked, _) = self.active_input_mut();
        if q.is_empty() {
            return false;
        }
        *cur = q.len();
        *marked = None;
        self.selected_all_slot = Some(slot);
        cx.notify();
        true
    }

    pub(crate) fn on_paste_action(
        &mut self,
        _: &PasteText,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.paste_into_active_input(window, cx) {
            cx.stop_propagation();
        }
    }

    pub(crate) fn on_copy_action(
        &mut self,
        _: &CopyText,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.copy_active_input(cx) {
            cx.stop_propagation();
        }
    }

    pub(crate) fn on_cut_action(
        &mut self,
        _: &CutText,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.cut_active_input(window, cx) {
            cx.stop_propagation();
        }
    }

    pub(crate) fn on_select_all_action(
        &mut self,
        _: &SelectAllText,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.select_all_active_input(cx) {
            cx.stop_propagation();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clamp_char_boundary_utf8() {
        let s = "微信WeChat";
        assert_eq!(clamp_char_boundary(s, 0), 0);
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
        let r_u8 = 0..4;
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

    #[test]
    fn test_paste_sanitizes_newlines_and_preserves_utf8() {
        let mut buf = "hello".to_string();
        let mut cur = buf.len();
        let mut marked = None;
        let sel = cur..cur;
        assert!(apply_paste_to_buffer(
            &mut buf,
            &mut cur,
            &mut marked,
            sel,
            " 微信\nApp\r🚀",
            false,
            None
        ));
        assert_eq!(buf, "hello 微信 App 🚀");
        assert_eq!(cur, buf.len());
        assert!(marked.is_none());
    }

    #[test]
    fn test_paste_replaces_marked_or_selected_range() {
        let mut buf = "旧词abc".to_string();
        let mut cur = 6;
        let mut marked = Some(0..6);
        assert!(apply_paste_to_buffer(
            &mut buf,
            &mut cur,
            &mut marked,
            6..6,
            "新词",
            false,
            None
        ));
        assert_eq!(buf, "新词abc");
        assert_eq!(cur, "新词".len());
        assert!(marked.is_none());

        // 全选替换
        let all = 0..buf.len();
        assert!(apply_paste_to_buffer(
            &mut buf,
            &mut cur,
            &mut marked,
            all,
            "Chrome",
            false,
            None
        ));
        assert_eq!(buf, "Chrome");
        assert_eq!(cur, 6);
    }

    #[test]
    fn test_password_paste_strips_newlines_and_enforces_limit() {
        let mut buf = "ab".to_string();
        let mut cur = 2;
        let mut marked = None;
        assert!(apply_paste_to_buffer(
            &mut buf,
            &mut cur,
            &mut marked,
            2..2,
            " p@ss\r\nword",
            true,
            Some(MAX_SUDO_PASSWORD_BYTES)
        ));
        assert_eq!(buf, "ab p@ssword");
        assert_eq!(cur, buf.len());

        let too_long = "x".repeat(MAX_SUDO_PASSWORD_BYTES);
        let sel = cur..cur;
        assert!(!apply_paste_to_buffer(
            &mut buf,
            &mut cur,
            &mut marked,
            sel,
            &too_long,
            true,
            Some(MAX_SUDO_PASSWORD_BYTES)
        ));
        assert_eq!(buf, "ab p@ssword");
    }
}
