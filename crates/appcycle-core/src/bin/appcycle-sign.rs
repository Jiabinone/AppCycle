use std::fs::{self, OpenOptions};
use std::io::Read;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::process;

use ed25519_dalek::{Signer, SigningKey};

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(B64_TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            B64_TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64_TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !clean.len().is_multiple_of(4) {
        return Err(appcycle_core::i18n::pick("Base64 长度不合法", "Invalid Base64 length").into());
    }
    let val = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some((c - b'A') as u32),
            b'a'..=b'z' => Some((c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((c - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    let invalid_char = || appcycle_core::i18n::pick("Base64 非法字符", "Invalid Base64 character");
    for chunk in clean.chunks(4) {
        let a = val(chunk[0]).ok_or_else(invalid_char)?;
        let b = val(chunk[1]).ok_or_else(invalid_char)?;
        let pad2 = chunk[2] == b'=';
        let pad3 = chunk[3] == b'=';
        let c = if pad2 {
            0
        } else {
            val(chunk[2]).ok_or_else(invalid_char)?
        };
        let d = if pad3 {
            0
        } else {
            val(chunk[3]).ok_or_else(invalid_char)?
        };
        let triple = (a << 18) | (b << 12) | (c << 6) | d;
        out.push(((triple >> 16) & 0xff) as u8);
        if !pad2 {
            out.push(((triple >> 8) & 0xff) as u8);
        }
        if !pad3 {
            out.push((triple & 0xff) as u8);
        }
    }
    Ok(out)
}

fn load_signing_key(path: &Path) -> Result<SigningKey, String> {
    let raw = fs::read_to_string(path).map_err(|e| {
        format!(
            "{}: {}",
            appcycle_core::i18n::pick("读取私钥失败", "Failed to read private key"),
            e
        )
    })?;
    let bytes = base64_decode(raw.trim())?;
    let arr: [u8; 32] = bytes.try_into().map_err(|_| {
        appcycle_core::i18n::pick(
            "私钥长度必须为 32 字节（Base64 编码）",
            "Private key must be 32 bytes (Base64 encoded)",
        )
        .to_string()
    })?;
    Ok(SigningKey::from_bytes(&arr))
}

fn cmd_keygen(key_path: &Path) -> Result<(), String> {
    if key_path.exists() {
        let sk = load_signing_key(key_path)?;
        println!("{}", base64_encode(sk.verifying_key().as_bytes()));
        return Ok(());
    }
    if let Some(parent) = key_path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            format!(
                "{}: {}",
                appcycle_core::i18n::pick("创建密钥目录失败", "Failed to create key directory"),
                e
            )
        })?;
        let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
    }
    let mut seed = [0u8; 32];
    let mut rng = fs::File::open("/dev/urandom").map_err(|e| {
        format!(
            "{}: {}",
            appcycle_core::i18n::pick("打开随机源失败", "Failed to open random source"),
            e
        )
    })?;
    rng.read_exact(&mut seed).map_err(|e| {
        format!(
            "{}: {}",
            appcycle_core::i18n::pick("读取随机字节失败", "Failed to read random bytes"),
            e
        )
    })?;

    let sk = SigningKey::from_bytes(&seed);
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(key_path)
        .map_err(|e| {
            format!(
                "{}: {}",
                appcycle_core::i18n::pick("写入私钥文件失败", "Failed to create private key file"),
                e
            )
        })?;
    use std::io::Write;
    writeln!(f, "{}", base64_encode(&seed)).map_err(|e| {
        format!(
            "{}: {}",
            appcycle_core::i18n::pick("保存私钥失败", "Failed to save private key"),
            e
        )
    })?;
    println!("{}", base64_encode(sk.verifying_key().as_bytes()));
    Ok(())
}

fn cmd_sign(key_path: &Path, target_path: &Path) -> Result<(), String> {
    let sk = load_signing_key(key_path)?;
    let data = fs::read(target_path).map_err(|e| {
        format!(
            "{}: {}",
            appcycle_core::i18n::pick("读取待签名文件失败", "Failed to read file to sign"),
            e
        )
    })?;
    let sig = sk.sign(&data);
    println!("{}", base64_encode(&sig.to_bytes()));
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let res = match args.get(1).map(String::as_str) {
        Some("keygen") if args.len() == 3 => cmd_keygen(Path::new(&args[2])),
        Some("sign") if args.len() == 4 => cmd_sign(Path::new(&args[2]), Path::new(&args[3])),
        Some("verify") if args.len() == 4 => {
            appcycle_core::self_update::verify_release_artifacts(Path::new(&args[2]), &args[3])
                .map(|digest| println!("{digest}"))
        }
        Some("pubkey") if args.len() == 3 => {
            load_signing_key(Path::new(&args[2])).map(|sk| {
                println!("{}", base64_encode(sk.verifying_key().as_bytes()));
            })
        }
        _ => Err(appcycle_core::i18n::pick(
            "用法:\n  appcycle-sign keygen <key_file>\n  appcycle-sign pubkey <key_file>\n  appcycle-sign sign <key_file> <artifact_file>\n  appcycle-sign verify <release.zip> <version>",
            "Usage:\n  appcycle-sign keygen <key_file>\n  appcycle-sign pubkey <key_file>\n  appcycle-sign sign <key_file> <artifact_file>\n  appcycle-sign verify <release.zip> <version>",
        )
        .into()),
    };
    if let Err(e) = res {
        eprintln!(
            "{}: {}",
            appcycle_core::i18n::pick("appcycle-sign 错误", "appcycle-sign error"),
            e
        );
        process::exit(1);
    }
}
