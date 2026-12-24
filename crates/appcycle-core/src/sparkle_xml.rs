//! Sparkle Appcast XML 轻量引号感知解析辅助函数。

pub(crate) fn unescape_xml_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

/// 引号感知属性提取器：跳过引号内内容，避免属性值中包含 `url=...` 等子串造成误取。
pub(crate) fn extract_attr(s: &str, key: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i] != b'>' {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let name_start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && !matches!(bytes[i], b'=' | b'>' | b'/')
        {
            i += 1;
        }
        if i == name_start {
            i += 1;
            continue;
        }
        let attr_name = &s[name_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || (bytes[i] != b'"' && bytes[i] != b'\'') {
            continue;
        }
        let quote = bytes[i];
        i += 1;
        let val_start = i;
        while i < bytes.len() && bytes[i] != quote {
            i += 1;
        }
        if i >= bytes.len() {
            return None;
        }
        let val = &s[val_start..i];
        i += 1;
        if attr_name == key {
            return Some(unescape_xml_entities(val));
        }
    }
    None
}

pub(crate) fn extract_tag(s: &str, tag: &str) -> Option<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let start = s.find(&open)? + open.len();
    let end = s[start..].find(&close)? + start;
    Some(unescape_xml_entities(&s[start..end]))
}

pub(crate) fn extract_enclosure_slice(item: &str) -> Option<&str> {
    let enc_idx = item.find("<enclosure")?;
    let next_ch = item[enc_idx + "<enclosure".len()..].chars().next()?;
    if !next_ch.is_whitespace() && next_ch != '>' && next_ch != '/' {
        return None;
    }
    let bytes = item.as_bytes();
    let mut i = enc_idx + "<enclosure".len();
    let mut in_quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        match in_quote {
            Some(q) if b == q => in_quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => in_quote = Some(b),
            None if b == b'>' => return Some(&item[enc_idx..i]),
            None => {}
        }
        i += 1;
    }
    Some(&item[enc_idx..])
}
