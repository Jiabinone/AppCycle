//! 不可信本地 `Info.plist` 安全限流读取器（防符号链接、FIFO 阻塞、超大文件与 bplist DAG 指数炸弹）
//! 及 CLI 终端输出控制字符/ANSI/OSC 转义序列净化器。

use serde::de::{self, DeserializeSeed, Deserializer, MapAccess, SeqAccess, Visitor};
use std::cell::Cell;
use std::fmt;
use std::io::{Cursor, Read};
use std::path::Path;

/// 单个 `Info.plist` / `LaunchAgent` plist 最大允许物理字节数（2 MiB）。
pub const MAX_PLIST_BYTES: u64 = 2 * 1024 * 1024;
/// 单个 plist 反序列化最大允许节点展开总数（零堆分配流式预检，阻断小体积 bplist DAG 共享节点指数展开炸弹）。
pub const MAX_PLIST_NODES: usize = 32_768;
/// 单个 plist 反序列化最大允许累计解码负载字节数（4 MiB，阻断 1 MiB `<data>`/`<string>` 被共享引用数万次的内存放大炸弹）。
pub const MAX_PLIST_DECODED_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy)]
struct NodeBudget<'a> {
    nodes: &'a Cell<usize>,
    decoded_bytes: &'a Cell<usize>,
}

impl<'a> NodeBudget<'a> {
    fn tick<E: de::Error>(self, payload_bytes: usize) -> Result<(), E> {
        let next_nodes = self.nodes.get().saturating_add(1);
        if next_nodes > MAX_PLIST_NODES {
            return Err(E::custom(crate::i18n::pick(
                "plist 节点展开数超出安全上限",
                "plist node expansion count exceeds safety limit",
            )));
        }
        let next_bytes = self
            .decoded_bytes
            .get()
            .saturating_add(16)
            .saturating_add(payload_bytes);
        if next_bytes > MAX_PLIST_DECODED_BYTES {
            return Err(E::custom(crate::i18n::pick(
                "plist 累计解码字节数超出安全上限",
                "plist total decoded byte size exceeds safety limit",
            )));
        }
        self.nodes.set(next_nodes);
        self.decoded_bytes.set(next_bytes);
        Ok(())
    }

    fn add_bytes<E: de::Error>(self, len: usize) -> Result<(), E> {
        let next_bytes = self.decoded_bytes.get().saturating_add(len);
        if next_bytes > MAX_PLIST_DECODED_BYTES {
            return Err(E::custom(crate::i18n::pick(
                "plist 字符串/二进制累计解码体积超出安全上限",
                "plist decoded string/binary size exceeds safety limit",
            )));
        }
        self.decoded_bytes.set(next_bytes);
        Ok(())
    }
}

impl<'de, 'a> DeserializeSeed<'de> for NodeBudget<'a> {
    type Value = ();

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: Deserializer<'de>,
    {
        self.tick(0)?;
        deserializer.deserialize_any(self)
    }
}

impl<'de, 'a> Visitor<'de> for NodeBudget<'a> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any plist value within node and byte budget")
    }

    fn visit_bool<E: de::Error>(self, _: bool) -> Result<(), E> {
        Ok(())
    }
    fn visit_i64<E: de::Error>(self, _: i64) -> Result<(), E> {
        Ok(())
    }
    fn visit_u64<E: de::Error>(self, _: u64) -> Result<(), E> {
        Ok(())
    }
    fn visit_f64<E: de::Error>(self, _: f64) -> Result<(), E> {
        Ok(())
    }
    fn visit_str<E: de::Error>(self, v: &str) -> Result<(), E> {
        self.add_bytes(v.len())
    }
    fn visit_bytes<E: de::Error>(self, v: &[u8]) -> Result<(), E> {
        self.add_bytes(v.len())
    }
    fn visit_none<E: de::Error>(self) -> Result<(), E> {
        Ok(())
    }
    fn visit_unit<E: de::Error>(self) -> Result<(), E> {
        Ok(())
    }
    fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        self.deserialize(d)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        while seq.next_element_seed(self)?.is_some() {}
        Ok(())
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        while map.next_entry_seed(self, self)?.is_some() {}
        Ok(())
    }
}

fn verify_plist_node_budget(bytes: &[u8]) -> Result<(), String> {
    struct RootProbe;
    impl<'de> serde::Deserialize<'de> for RootProbe {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            let nodes = Cell::new(0usize);
            let decoded_bytes = Cell::new(0usize);
            let budget = NodeBudget {
                nodes: &nodes,
                decoded_bytes: &decoded_bytes,
            };
            budget.deserialize(d)?;
            Ok(RootProbe)
        }
    }
    plist::from_bytes::<RootProbe>(bytes)
        .map(|_| ())
        .map_err(|e| {
            format!(
                "{}: {}",
                crate::i18n::pick("plist 安全预检未通过", "plist safety pre-check failed"),
                e
            )
        })
}

/// 以 `O_NOFOLLOW | O_NONBLOCK` 安全读取不可信 `.plist` 文件，限制物理体积与节点展开总数。
pub fn read_plist_value_safe(path: &Path) -> Result<plist::Value, String> {
    let bytes = read_regular_file_bounded(path, MAX_PLIST_BYTES)?;
    verify_plist_node_budget(&bytes)?;
    plist::Value::from_reader(Cursor::new(&bytes)).map_err(|e| {
        format!(
            "{}: {}",
            crate::i18n::pick("解析 plist 失败", "Failed to parse plist"),
            e
        )
    })
}

/// 安全读取 `.plist` 并转换为顶层 `Dictionary`。
pub fn read_plist_dict_safe(path: &Path) -> Option<plist::Dictionary> {
    read_plist_value_safe(path).ok()?.into_dictionary()
}

#[cfg(unix)]
fn read_regular_file_bounded(path: &Path, max_bytes: u64) -> Result<Vec<u8>, String> {
    use std::fs::OpenOptions;
    use std::os::unix::fs::OpenOptionsExt;

    // macOS / BSD fcntl.h: O_NONBLOCK = 0x0004, O_NOFOLLOW = 0x0100
    #[cfg(target_os = "macos")]
    const SAFE_OPEN_FLAGS: i32 = 0x0004 | 0x0100;
    #[cfg(not(target_os = "macos"))]
    const SAFE_OPEN_FLAGS: i32 = 0;

    let lmeta = std::fs::symlink_metadata(path).map_err(|e| {
        format!(
            "{}: {}",
            crate::i18n::pick("无法读取文件元数据", "Failed to read file metadata"),
            e
        )
    })?;
    if lmeta.file_type().is_symlink() || !lmeta.is_file() {
        return Err(crate::i18n::pick(
            "拒绝读取符号链接或非常规文件（FIFO/设备节点）",
            "Refusing to read symbolic link or non-regular file (FIFO/device node)",
        )
        .into());
    }
    if lmeta.len() > max_bytes {
        return Err(match crate::i18n::current_locale() {
            crate::i18n::Locale::ZhHans => format!("文件体积 {} 超出安全上限", lmeta.len()),
            crate::i18n::Locale::En => format!("File size {} exceeds safety limit", lmeta.len()),
        });
    }

    let file = OpenOptions::new()
        .read(true)
        .custom_flags(SAFE_OPEN_FLAGS)
        .open(path)
        .map_err(|e| {
            format!(
                "{}: {}",
                crate::i18n::pick("安全打开文件失败", "Failed to safely open file"),
                e
            )
        })?;
    let fmeta = file.metadata().map_err(|e| {
        format!(
            "{}: {}",
            crate::i18n::pick("读取句柄元数据失败", "Failed to read file handle metadata"),
            e
        )
    })?;
    if !fmeta.is_file() || fmeta.len() > max_bytes {
        return Err(crate::i18n::pick(
            "打开后复核发现非常规文件或体积超限",
            "Post-open verification found non-regular file or oversized content",
        )
        .into());
    }

    let cap = (fmeta.len() as usize).min(max_bytes as usize);
    let mut buf = Vec::with_capacity(cap);
    file.take(max_bytes.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|e| {
            format!(
                "{}: {}",
                crate::i18n::pick("读取文件内容失败", "Failed to read file content"),
                e
            )
        })?;
    if (buf.len() as u64) > max_bytes {
        return Err(crate::i18n::pick(
            "文件实际读取字节数超出安全上限",
            "Actual bytes read exceed safety limit",
        )
        .into());
    }
    Ok(buf)
}

#[cfg(not(unix))]
fn read_regular_file_bounded(path: &Path, max_bytes: u64) -> Result<Vec<u8>, String> {
    let meta = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if meta.file_type().is_symlink() || !meta.is_file() || meta.len() > max_bytes {
        return Err(crate::i18n::pick(
            "非常规文件或体积超限",
            "Non-regular file or size limit exceeded",
        )
        .into());
    }
    std::fs::read(path).map_err(|e| e.to_string())
}

/// 净化输出到 CLI 终端的不可信进程名、应用名与文件路径：
/// 完整剥离 ANSI CSI (`\x1b[...`)、OSC (`\x1b]...(\x07|\x1b\\)`) 序列，并将所有剩余控制字符替换为空格。
pub fn sanitize_terminal_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    let _ = chars.next();
                    for ch in chars.by_ref() {
                        if ('@'..='~').contains(&ch) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    let _ = chars.next();
                    while let Some(ch) = chars.next() {
                        if ch == '\x07' {
                            break;
                        }
                        if ch == '\x1b' && chars.peek() == Some(&'\\') {
                            let _ = chars.next();
                            break;
                        }
                    }
                }
                Some(_) => {
                    let _ = chars.next();
                }
                None => {}
            }
            continue;
        }
        if c.is_control() {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_terminal_strips_csi_osc_and_control_chars() {
        let evil = "bad\x1b[31mRed\x1b[0m\x1b]52;c;SGVsbG8=\x07App\r\nFakeLine\x08";
        let clean = sanitize_terminal_text(evil);
        assert_eq!(clean, "badRedApp  FakeLine ");
        assert!(!clean.chars().any(|c| c.is_control()));
    }

    #[cfg(unix)]
    #[test]
    fn read_plist_value_safe_rejects_symlinks() {
        let dir = std::env::temp_dir().join(format!("appcycle_plist_safe_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let real = dir.join("real.plist");
        std::fs::write(
            &real,
            b"<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><dict><key>K</key><string>V</string></dict></plist>",
        )
        .expect("write real");
        let link = dir.join("link.plist");
        std::os::unix::fs::symlink(&real, &link).expect("symlink");

        assert!(read_plist_dict_safe(&real).is_some());
        assert!(read_plist_value_safe(&link).is_err());

        // 验证超节点上限的膨胀 plist 在零堆树分配预检阶段即被拦截（一次 repeat 消除 32K 次循环）
        let bomb = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><array>{}</array></plist>",
            "<true/>".repeat(MAX_PLIST_NODES + 2)
        );
        assert!(verify_plist_node_budget(bomb.as_bytes()).is_err());

        // 验证节点数很少（仅 10 个节点）但跨节点累计解码字节超过 4 MiB 上限时被拦截（repeat 消除循环）
        let single_tag = format!("<string>{}</string>", "A".repeat(540 * 1024));
        let byte_bomb = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><plist version=\"1.0\"><array>{}</array></plist>",
            single_tag.repeat(8)
        );
        assert!(verify_plist_node_budget(byte_bomb.as_bytes()).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
