//! 将已缓存或长期持有状态中的双语显示字段按目标语言原地重译，
//! 消除运行期热切换语言及冷启动加载旧版 `snapshot_cache.json` 时的中英混杂。

use crate::i18n::Locale;
use crate::i18n_core;
use crate::models::{AppEntry, CleanupItem, StartupItem, UpdateItem};
use crate::project_purge::PurgeArtifact;

const EXACT_PAIRS: &[(&str, &str)] = &[
    ("今天", "Today"),
    ("昨天", "Yesterday"),
    ("未知", "Unknown"),
    ("正在校验详情…", "Verifying details…"),
    ("Apple Inc. (系统保护)", "Apple Inc. (System)"),
    ("Mac App Store 签名", "Mac App Store"),
    ("本地安装应用", "Local App"),
    ("后台 Launchd 任务配置", "Background launchd task"),
    ("来源：Homebrew Formula", "Source: Homebrew Formula"),
    ("来源：官方 Cask 清单", "Source: official Cask registry"),
    ("来源：Mac App Store", "Source: Mac App Store"),
    ("来源：Electron 更新源", "Source: Electron update feed"),
    ("来源：Rustup 官方通道", "Source: Rustup official channel"),
    ("来源：Cargo (crates.io)", "Source: Cargo (crates.io)"),
];

fn swap_exact(s: &str, zh: &str, en: &str, loc: Locale) -> Option<String> {
    if s == zh || s == en {
        Some(match loc {
            Locale::ZhHans => zh.to_string(),
            Locale::En => en.to_string(),
        })
    } else {
        None
    }
}

fn swap_prefix(s: &str, zh_pfx: &str, en_pfx: &str, loc: Locale) -> Option<String> {
    let rest = s.strip_prefix(zh_pfx).or_else(|| s.strip_prefix(en_pfx))?;
    Some(match loc {
        Locale::ZhHans => format!("{}{}", zh_pfx, rest),
        Locale::En => format!("{}{}", en_pfx, rest),
    })
}

fn swap_wrap(
    s: &str,
    zh_p: &str,
    zh_s: &str,
    en_p: &str,
    en_s: &str,
    loc: Locale,
) -> Option<String> {
    let inner = s
        .strip_prefix(zh_p)
        .and_then(|r| r.strip_suffix(zh_s))
        .or_else(|| s.strip_prefix(en_p).and_then(|r| r.strip_suffix(en_s)))?;
    Some(match loc {
        Locale::ZhHans => format!("{}{}{}", zh_p, inner, zh_s),
        Locale::En => format!("{}{}{}", en_p, inner, en_s),
    })
}

pub fn relocalize_age_label(raw: &str, loc: Locale) -> String {
    let s = raw.trim();
    if let Some(v) = swap_exact(s, "今天", "Today", loc)
        .or_else(|| swap_exact(s, "昨天", "Yesterday", loc))
        .or_else(|| swap_exact(s, "未知", "Unknown", loc))
    {
        return v;
    }
    if let Some(num) = s
        .strip_suffix(" 天前")
        .or_else(|| s.strip_suffix(" days ago"))
        .or_else(|| s.strip_suffix(" day ago"))
        .and_then(|n| n.trim().parse::<u32>().ok())
    {
        return match loc {
            Locale::ZhHans => {
                if num == 0 {
                    "今天".into()
                } else if num == 1 {
                    "昨天".into()
                } else {
                    format!("{} 天前", num)
                }
            }
            Locale::En => {
                if num == 0 {
                    "Today".into()
                } else if num == 1 {
                    "Yesterday".into()
                } else {
                    format!("{} days ago", num)
                }
            }
        };
    }
    if let Some(num) = s
        .strip_suffix(" 个月前")
        .or_else(|| s.strip_suffix(" months ago"))
        .or_else(|| s.strip_suffix(" month ago"))
        .and_then(|n| n.trim().parse::<u32>().ok())
    {
        return match loc {
            Locale::ZhHans => format!("{} 个月前", num),
            Locale::En => format!("{} {} ago", num, if num == 1 { "month" } else { "months" }),
        };
    }
    if let Some(num) = s
        .strip_suffix(" 年前")
        .or_else(|| s.strip_suffix(" years ago"))
        .or_else(|| s.strip_suffix(" year ago"))
        .and_then(|n| n.trim().parse::<u32>().ok())
    {
        return match loc {
            Locale::ZhHans => format!("{} 年前", num),
            Locale::En => format!("{} {} ago", num, if num == 1 { "year" } else { "years" }),
        };
    }
    raw.to_string()
}

pub fn relocalize_timestamp_label(raw: &str, loc: Locale) -> String {
    let s = raw.trim();
    if let Some(v) = swap_prefix(s, "今天 ", "Today ", loc)
        .or_else(|| swap_prefix(s, "昨天 ", "Yesterday ", loc))
        .or_else(|| swap_exact(s, "今天", "Today", loc))
        .or_else(|| swap_exact(s, "昨天", "Yesterday", loc))
    {
        return v;
    }
    raw.to_string()
}

pub fn relocalize_signed_by(raw: &str, loc: Locale) -> String {
    for (zh, en) in EXACT_PAIRS {
        if let Some(v) = swap_exact(raw, zh, en, loc) {
            return v;
        }
    }
    raw.to_string()
}

pub fn relocalize_cleanup_name(raw: &str, loc: Locale) -> String {
    for &(_, zh, en) in i18n_core::BASE_KNOWN_CACHES
        .iter()
        .chain(i18n_core::DEV_KNOWN_CACHES.iter())
        .chain(i18n_core::SPECIAL_XCODE_TARGETS.iter())
        .chain(i18n_core::SPECIAL_CONTAINER_TARGETS.iter())
    {
        if let Some(v) = swap_exact(raw, zh, en, loc) {
            return v;
        }
    }
    if let Some(v) = swap_exact(
        raw,
        i18n_core::lmstudio_models_label(Locale::ZhHans),
        i18n_core::lmstudio_models_label(Locale::En),
        loc,
    ) {
        return v;
    }
    if let Some(v) = swap_wrap(raw, "", "（应用缓存）", "", " (App Cache)", loc)
        .or_else(|| {
            swap_wrap(
                raw,
                "HuggingFace 数据集 · ",
                "",
                "HuggingFace Dataset · ",
                "",
                loc,
            )
        })
        .or_else(|| {
            swap_wrap(
                raw,
                "HuggingFace 模型 · ",
                "",
                "HuggingFace Model · ",
                "",
                loc,
            )
        })
        .or_else(|| swap_prefix(raw, "安装包 · ", "Installer · ", loc))
        .or_else(|| swap_prefix(raw, "孤儿残留 · ", "Orphan Residual · ", loc))
    {
        return v;
    }
    if let Some(n) = raw
        .strip_prefix("Ollama 本地模型权重（")
        .and_then(|r| r.strip_suffix(" 个模型）"))
        .or_else(|| {
            raw.strip_prefix("Ollama local model weights (")
                .and_then(|r| r.strip_suffix(" models)"))
        })
        .or_else(|| {
            raw.strip_prefix("Ollama local model weights (")
                .and_then(|r| r.strip_suffix(" model)"))
        })
        .and_then(|n| n.trim().parse::<usize>().ok())
    {
        return i18n_core::ollama_weights_label(n, loc);
    }
    raw.to_string()
}

pub fn relocalize_startup_desc(raw: &str, loc: Locale) -> String {
    swap_prefix(raw, "启动程序：", "Program: ", loc)
        .or_else(|| swap_prefix(raw, "启动命令：", "Command: ", loc))
        .or_else(|| swap_exact(raw, "后台 Launchd 任务配置", "Background launchd task", loc))
        .unwrap_or_else(|| raw.to_string())
}

pub fn relocalize_update_notes(raw: &str, loc: Locale) -> String {
    for (zh, en) in EXACT_PAIRS {
        if let Some(v) = swap_exact(raw, zh, en, loc) {
            return v;
        }
    }
    swap_wrap(
        raw,
        "Homebrew Cask 可用更新 (",
        ")",
        "Homebrew Cask update available (",
        ")",
        loc,
    )
    .or_else(|| {
        swap_wrap(
            raw,
            "来源：Homebrew Cask API (",
            ")",
            "Source: Homebrew Cask API (",
            ")",
            loc,
        )
    })
    .or_else(|| {
        swap_wrap(
            raw,
            "来源：",
            " 全局包 (npmjs.org)",
            "Source: ",
            " global package (npmjs.org)",
            loc,
        )
    })
    .or_else(|| {
        swap_wrap(
            raw,
            "来源：Python ",
            " 隔离环境 CLI (pypi.org)",
            "Source: Python ",
            " isolated CLI (pypi.org)",
            loc,
        )
    })
    .or_else(|| {
        swap_wrap(
            raw,
            "来源：Go 全局二进制 (",
            ")",
            "Source: Go global binary (",
            ")",
            loc,
        )
    })
    .or_else(|| {
        swap_wrap(
            raw,
            "来源：GitHub CLI 扩展 (",
            ")",
            "Source: GitHub CLI extension (",
            ")",
            loc,
        )
    })
    .or_else(|| swap_prefix(raw, "来源：", "Source: ", loc))
    .unwrap_or_else(|| raw.to_string())
}

pub fn relocalize_app_state(
    apps: &mut [AppEntry],
    cleanup: &mut [CleanupItem],
    startup: &mut [StartupItem],
    updates: &mut [UpdateItem],
    purge: &mut [PurgeArtifact],
    loc: Locale,
) {
    for app in apps {
        app.last_opened_label = relocalize_age_label(&app.last_opened_label, loc);
        app.signed_by = relocalize_signed_by(&app.signed_by, loc);
    }
    for item in cleanup {
        item.name = relocalize_cleanup_name(&item.name, loc);
        item.age_label = relocalize_age_label(&item.age_label, loc);
    }
    for item in startup {
        item.description = relocalize_startup_desc(&item.description, loc);
    }
    for item in updates {
        item.notes = relocalize_update_notes(&item.notes, loc);
    }
    for item in purge {
        item.age_label = relocalize_age_label(&item.age_label, loc);
    }
}
