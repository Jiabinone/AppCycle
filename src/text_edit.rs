use std::ops::Range;

use crate::search_input::clamp_char_boundary;

/// 单行输入框选区状态：`anchor` 为固定起点，`head` 为活动光标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TextSelection {
    pub(crate) anchor: usize,
    pub(crate) head: usize,
}

impl TextSelection {
    pub(crate) fn collapsed(pos: usize) -> Self {
        Self {
            anchor: pos,
            head: pos,
        }
    }

    pub(crate) fn range(self) -> Range<usize> {
        if self.anchor <= self.head {
            self.anchor..self.head
        } else {
            self.head..self.anchor
        }
    }

    pub(crate) fn is_empty(self) -> bool {
        self.anchor == self.head
    }

    pub(crate) fn clamp(&mut self, text: &str) {
        self.anchor = clamp_char_boundary(text, self.anchor);
        self.head = clamp_char_boundary(text, self.head);
    }
}

pub(crate) fn prev_char_boundary(text: &str, pos: usize) -> usize {
    let cur = clamp_char_boundary(text, pos);
    if cur == 0 {
        return 0;
    }
    let prev = text[..cur]
        .chars()
        .last()
        .map(|c| c.len_utf8())
        .unwrap_or(0);
    cur.saturating_sub(prev)
}

pub(crate) fn next_char_boundary(text: &str, pos: usize) -> usize {
    let cur = clamp_char_boundary(text, pos);
    if cur >= text.len() {
        return text.len();
    }
    let next = text[cur..]
        .chars()
        .next()
        .map(|c| c.len_utf8())
        .unwrap_or(0);
    (cur + next).min(text.len())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CharClass {
    Space,
    Word,
    Punct,
}

fn char_class(c: char) -> CharClass {
    if c.is_whitespace() {
        CharClass::Space
    } else if c.is_alphanumeric() || c == '_' {
        CharClass::Word
    } else {
        CharClass::Punct
    }
}

/// macOS 风格向左按词跳转（`⌥ + ←` / `⌥ + Backspace`）。
pub(crate) fn prev_word_boundary(text: &str, pos: usize) -> usize {
    let mut cur = clamp_char_boundary(text, pos);
    while cur > 0 {
        let prev = prev_char_boundary(text, cur);
        let Some(ch) = text[prev..cur].chars().next() else {
            break;
        };
        if char_class(ch) != CharClass::Space {
            break;
        }
        cur = prev;
    }
    if cur == 0 {
        return 0;
    }
    let first_prev = prev_char_boundary(text, cur);
    let target_class = text[first_prev..cur]
        .chars()
        .next()
        .map(char_class)
        .unwrap_or(CharClass::Word);
    cur = first_prev;
    while cur > 0 {
        let prev = prev_char_boundary(text, cur);
        let Some(ch) = text[prev..cur].chars().next() else {
            break;
        };
        if char_class(ch) != target_class {
            break;
        }
        cur = prev;
    }
    cur
}

/// macOS 风格向右按词跳转（`⌥ + →` / `⌥ + Delete`）。
pub(crate) fn next_word_boundary(text: &str, pos: usize) -> usize {
    let mut cur = clamp_char_boundary(text, pos);
    while cur < text.len() {
        let next = next_char_boundary(text, cur);
        let Some(ch) = text[cur..next].chars().next() else {
            break;
        };
        if char_class(ch) != CharClass::Space {
            break;
        }
        cur = next;
    }
    if cur >= text.len() {
        return text.len();
    }
    let first_next = next_char_boundary(text, cur);
    let target_class = text[cur..first_next]
        .chars()
        .next()
        .map(char_class)
        .unwrap_or(CharClass::Word);
    cur = first_next;
    while cur < text.len() {
        let next = next_char_boundary(text, cur);
        let Some(ch) = text[cur..next].chars().next() else {
            break;
        };
        if char_class(ch) != target_class {
            break;
        }
        cur = next;
    }
    cur
}

/// 双击选词范围（与 macOS 原生选词一致）。
pub(crate) fn word_range_at(text: &str, pos: usize) -> Range<usize> {
    if text.is_empty() {
        return 0..0;
    }
    let cur = clamp_char_boundary(text, pos);
    let probe = if cur < text.len() {
        cur
    } else {
        prev_char_boundary(text, cur)
    };
    let next = next_char_boundary(text, probe);
    let target = text[probe..next]
        .chars()
        .next()
        .map(char_class)
        .unwrap_or(CharClass::Word);

    let mut start = probe;
    while start > 0 {
        let prev = prev_char_boundary(text, start);
        let Some(ch) = text[prev..start].chars().next() else {
            break;
        };
        if char_class(ch) != target {
            break;
        }
        start = prev;
    }

    let mut end = next;
    while end < text.len() {
        let n = next_char_boundary(text, end);
        let Some(ch) = text[end..n].chars().next() else {
            break;
        };
        if char_class(ch) != target {
            break;
        }
        end = n;
    }
    start..end
}

/// 密码掩码模式下，把明文字节偏移映射为显示文本（`•` 重复）中的 UTF-8 字节偏移。
pub(crate) fn raw_byte_to_display_byte(raw: &str, masked: bool, raw_byte: usize) -> usize {
    let clamped = clamp_char_boundary(raw, raw_byte);
    if !masked {
        return clamped;
    }
    raw[..clamped].chars().count() * '•'.len_utf8()
}

/// 密码掩码模式下，把显示文本（`•` 重复）中的 UTF-8 字节偏移映射回明文字节偏移。
pub(crate) fn display_byte_to_raw_byte(raw: &str, masked: bool, display_byte: usize) -> usize {
    if !masked {
        return clamp_char_boundary(raw, display_byte);
    }
    let bullet_len = '•'.len_utf8();
    let char_idx = display_byte / bullet_len;
    raw.char_indices()
        .nth(char_idx)
        .map(|(idx, _)| idx)
        .unwrap_or(raw.len())
}

pub(crate) fn move_left(text: &str, sel: &mut TextSelection, extend: bool, word: bool, line: bool) {
    sel.clamp(text);
    if !extend && !sel.is_empty() && !line {
        let start = sel.range().start;
        *sel = TextSelection::collapsed(start);
        return;
    }
    let target = if line {
        0
    } else if word {
        prev_word_boundary(text, sel.head)
    } else {
        prev_char_boundary(text, sel.head)
    };
    sel.head = target;
    if !extend {
        sel.anchor = target;
    }
}

pub(crate) fn move_right(
    text: &str,
    sel: &mut TextSelection,
    extend: bool,
    word: bool,
    line: bool,
) {
    sel.clamp(text);
    if !extend && !sel.is_empty() && !line {
        let end = sel.range().end;
        *sel = TextSelection::collapsed(end);
        return;
    }
    let target = if line {
        text.len()
    } else if word {
        next_word_boundary(text, sel.head)
    } else {
        next_char_boundary(text, sel.head)
    };
    sel.head = target;
    if !extend {
        sel.anchor = target;
    }
}

pub(crate) fn move_home(text: &str, sel: &mut TextSelection, extend: bool) {
    sel.clamp(text);
    sel.head = 0;
    if !extend {
        sel.anchor = 0;
    }
}

pub(crate) fn move_end(text: &str, sel: &mut TextSelection, extend: bool) {
    sel.clamp(text);
    sel.head = text.len();
    if !extend {
        sel.anchor = text.len();
    }
}

pub(crate) fn delete_backward(
    text: &mut String,
    sel: &mut TextSelection,
    word: bool,
    line: bool,
    is_password: bool,
) -> bool {
    sel.clamp(text);
    let range = if !sel.is_empty() {
        sel.range()
    } else if sel.head == 0 {
        return false;
    } else if line {
        0..sel.head
    } else if word {
        prev_word_boundary(text, sel.head)..sel.head
    } else {
        prev_char_boundary(text, sel.head)..sel.head
    };
    if is_password && range.start == 0 && range.end == text.len() {
        appcycle_core::brew_askpass::zeroize_secret(text);
    } else {
        text.replace_range(range.clone(), "");
    }
    *sel = TextSelection::collapsed(range.start);
    true
}

pub(crate) fn delete_forward(
    text: &mut String,
    sel: &mut TextSelection,
    word: bool,
    is_password: bool,
) -> bool {
    sel.clamp(text);
    let range = if !sel.is_empty() {
        sel.range()
    } else if sel.head >= text.len() {
        return false;
    } else if word {
        sel.head..next_word_boundary(text, sel.head)
    } else {
        sel.head..next_char_boundary(text, sel.head)
    };
    if is_password && range.start == 0 && range.end == text.len() {
        appcycle_core::brew_askpass::zeroize_secret(text);
    } else {
        text.replace_range(range.clone(), "");
    }
    *sel = TextSelection::collapsed(range.start);
    true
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_selection_and_word_jumps_work_on_paths_and_cjk() {
        let s = "GHSaiMo/codex-mobile 微信";
        let mut sel = TextSelection::collapsed(s.len());

        // Shift + Left 选最后一个汉字
        move_left(s, &mut sel, true, false, false);
        assert_eq!(&s[sel.range()], "信");

        // Shift + Option + Left 扩选到中文词首
        move_left(s, &mut sel, true, true, false);
        assert_eq!(&s[sel.range()], "微信");

        // 无 Shift 按 Left 折叠到选区起点
        move_left(s, &mut sel, false, false, false);
        assert!(sel.is_empty());
        assert_eq!(&s[sel.head..], "微信");

        // Option + Left 跳过空格与 "mobile"
        move_left(s, &mut sel, false, true, false);
        assert_eq!(&s[sel.head..], "mobile 微信");

        // Shift + Cmd + Left 选至行首
        move_left(s, &mut sel, true, false, true);
        assert_eq!(&s[sel.range()], "GHSaiMo/codex-");
    }

    #[test]
    fn double_click_word_range_selects_identifier_or_separator() {
        let s = "GHSaiMo/codex-mobile";
        let r = word_range_at(s, 10);
        assert_eq!(&s[r], "codex");

        let slash_idx = s.find('/').unwrap_or(0);
        let r_slash = word_range_at(s, slash_idx);
        assert_eq!(&s[r_slash], "/");
    }

    #[test]
    fn delete_backward_respects_selection_word_and_line() {
        let mut s = "brew install codex".to_string();
        let mut sel = TextSelection {
            anchor: 5,
            head: 12,
        };
        assert!(delete_backward(&mut s, &mut sel, false, false, false));
        assert_eq!(s, "brew  codex");
        assert_eq!(sel, TextSelection::collapsed(5));

        sel = TextSelection::collapsed(s.len());
        assert!(delete_backward(&mut s, &mut sel, true, false, false));
        assert_eq!(s, "brew  ");

        assert!(delete_backward(&mut s, &mut sel, false, true, false));
        assert_eq!(s, "");
    }

    #[test]
    fn masked_password_index_roundtrip_handles_multibyte_utf8() {
        let raw = "p@密码!";
        for (byte_idx, _) in raw.char_indices() {
            let disp = raw_byte_to_display_byte(raw, true, byte_idx);
            assert_eq!(display_byte_to_raw_byte(raw, true, disp), byte_idx);
        }
        let end_disp = raw_byte_to_display_byte(raw, true, raw.len());
        assert_eq!(display_byte_to_raw_byte(raw, true, end_disp), raw.len());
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
            Some(256)
        ));
        assert_eq!(buf, "ab p@ssword");
        assert_eq!(cur, buf.len());

        let too_long = "x".repeat(256);
        let sel = cur..cur;
        assert!(!apply_paste_to_buffer(
            &mut buf,
            &mut cur,
            &mut marked,
            sel,
            &too_long,
            true,
            Some(256)
        ));
        assert_eq!(buf, "ab p@ssword");
    }
}
