use std::process::Command;

use crate::models::{AppEntry, UpdateItem, UpdateSource};
use crate::sparkle_xml::{extract_attr, extract_enclosure_slice, extract_tag};
use crate::update_verify::is_https_url;

pub type AppcastEntry = (String, Option<String>, Option<String>, Option<i64>);

/// 从 Sparkle Appcast XML 中提取最新 `shortVersionString`（优先）或 `version`、下载 URL、`edSignature` 与 `pubDate`。
pub fn parse_appcast_latest_full(xml: &str) -> Option<AppcastEntry> {
    let mut best_ver: Option<String> = None;
    let mut best_url: Option<String> = None;
    let mut best_ed_sig: Option<String> = None;
    let mut best_pub: Option<i64> = None;

    for chunk in xml.split("<item").skip(1) {
        if !chunk.starts_with(['>', ' ', '\t', '\n', '\r']) {
            continue;
        }
        let item_end = chunk.find("</item>").unwrap_or(chunk.len());
        let item = &chunk[..item_end];

        // 遵循 Sparkle 2 规范：默认通道跳过所有显式标记了非稳定 <sparkle:channel>（如 Beta / Nightly）的条目
        if let Some(ch) = extract_tag(item, "sparkle:channel") {
            let ch_low = ch.trim().to_ascii_lowercase();
            if !ch_low.is_empty()
                && !matches!(
                    ch_low.as_str(),
                    "default" | "stable" | "release" | "production"
                )
            {
                continue;
            }
        }

        let enc_slice = extract_enclosure_slice(item);
        let ver = enc_slice
            .and_then(|e| extract_attr(e, "sparkle:shortVersionString"))
            .or_else(|| extract_tag(item, "sparkle:shortVersionString"))
            .or_else(|| enc_slice.and_then(|e| extract_attr(e, "sparkle:version")))
            .or_else(|| extract_tag(item, "sparkle:version"));

        let Some(v) = ver else {
            continue;
        };
        let v_clean = v.trim().trim_start_matches('v').to_string();
        if v_clean.is_empty() {
            continue;
        }
        let url = enc_slice.and_then(|e| extract_attr(e, "url"));
        let ed_sig = enc_slice.and_then(|e| extract_attr(e, "sparkle:edSignature"));
        let pub_ts = extract_tag(item, "pubDate")
            .and_then(|s| crate::release_date::parse_release_timestamp(&s));

        match &best_ver {
            None => {
                best_ver = Some(v_clean);
                best_url = url;
                best_ed_sig = ed_sig;
                best_pub = pub_ts;
            }
            Some(cur) if is_newer_version(&v_clean, cur) => {
                best_ver = Some(v_clean);
                best_url = url;
                best_ed_sig = ed_sig;
                best_pub = pub_ts;
            }
            _ => {}
        }
    }

    best_ver.map(|v| (v, best_url, best_ed_sig, best_pub))
}

/// 从 Sparkle Appcast XML 中提取最新 `shortVersionString`（优先）或 `version`、下载 URL 与 `edSignature`。
pub fn parse_appcast_latest_with_sig(
    xml: &str,
) -> Option<(String, Option<String>, Option<String>)> {
    parse_appcast_latest_full(xml).map(|(v, url, sig, _)| (v, url, sig))
}

/// 从 Sparkle Appcast XML 中提取最新 `shortVersionString`（优先）或 `version` 与下载 URL。
pub fn parse_appcast_latest(xml: &str) -> Option<(String, Option<String>)> {
    parse_appcast_latest_with_sig(xml).map(|(v, url, _)| (v, url))
}

/// 组合 `CFBundleShortVersionString` 与 `CFBundleVersion` 生成面向更新卡片展示的完整本地版本号。
/// 例如：`16.118` + `16.118.26121439` -> `16.118.26121439`；`2.20.6` + `2652`（对比 `2.20.6.2655`）-> `2.20.6.2652`。
pub fn display_installed_version(
    short_ver: &str,
    build_ver: Option<&str>,
    to_version: &str,
) -> String {
    let sv = short_ver.trim();
    let Some(bv_raw) = build_ver else {
        return sv.to_string();
    };
    let bv = bv_raw.trim();
    if bv.is_empty() || bv.eq_ignore_ascii_case(sv) {
        return sv.to_string();
    }
    let prefix = format!("{}.", sv);
    if bv.starts_with(&prefix) {
        return bv.to_string();
    }
    let sv_dots = sv.bytes().filter(|&b| b == b'.').count();
    let to_dots = to_version.trim().bytes().filter(|&b| b == b'.').count();
    if to_dots == sv_dots + 1 && bv.len() >= 3 && bv.bytes().all(|b| b.is_ascii_digit()) {
        return format!("{}.{}", sv, bv);
    }
    sv.to_string()
}

/// 识别标准语义预发布后缀（如 `-alpha.1` / `-beta2` / `-pre.1` / `-rc.2`），忽略 git hash 与纯数字修订 `-2`。
fn parse_prerelease_rank(v: &str) -> Option<(u8, Vec<u64>)> {
    let base = v.trim().split([',', '+']).next().unwrap_or("");
    let (_, suffix) = base.split_once('-')?;
    let low = suffix.trim().to_ascii_lowercase();
    let (stage, rest) = if let Some(r) = low.strip_prefix("alpha") {
        (1u8, r)
    } else if let Some(r) = low.strip_prefix("beta") {
        (2u8, r)
    } else if let Some(r) = low.strip_prefix("pre") {
        (3u8, r)
    } else {
        let r = low.strip_prefix("rc")?;
        (4u8, r)
    };
    let nums: Vec<u64> = rest
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<u64>().ok())
        .collect();
    Some((stage, nums))
}

/// 精确判断远端版本是否严格高于本地应用（综合 `CFBundleShortVersionString`、`CFBundleVersion` 与 Cask `,build` 第二段）。
/// 彻底消除 `WeChat 4.2.2 (270861) vs 4.2.2.13,270861`、`UTM 5.0.9 vs 5.0.9-2` 误报，
/// 同时精准检出 `Excel 16.118 (16.118.26121439) -> 16.118.26121929` 与 `AdGuard 2.20.6 (2652) -> 2.20.6.2655` 真更新。
pub fn is_newer_than_app(remote: &str, short_ver: &str, build_ver: Option<&str>) -> bool {
    let remote_trimmed = remote.trim();
    let (remote_main, remote_csv_build) = match remote_trimmed.split_once(',') {
        Some((main, rest)) => (
            main.trim(),
            Some(rest.split(',').next().unwrap_or("").trim()),
        ),
        None => (remote_trimmed, None),
    };

    // 0. 若 Cask 版本携带 `,build`（如 `4.2.2.13,270861`）且与本地 CFBundleVersion 完全一致，必然已是同一版本
    if let (Some(rb), Some(bv)) = (remote_csv_build, build_ver)
        && !rb.is_empty()
        && rb.eq_ignore_ascii_case(bv.trim())
    {
        return false;
    }

    let parse_nums = |v: &str| -> Vec<u64> {
        let s = v.trim().trim_start_matches('v');
        let s = s.split(',').next().unwrap_or(s);
        let s = s.split('+').next().unwrap_or(s);
        let s = match s.split_once('-') {
            Some((left, right)) if right.chars().any(|c| c.is_ascii_alphabetic()) => left,
            _ => s,
        };
        s.split(|c: char| !c.is_ascii_digit())
            .filter(|part| !part.is_empty())
            .filter_map(|part| part.parse::<u64>().ok())
            .collect()
    };

    let r = parse_nums(remote_main);
    let l = parse_nums(short_ver);
    if r.is_empty() || l.is_empty() {
        return false;
    }

    // 1. 若远端主版本字符串直接等于本地 CFBundleVersion，必然已是同一版本
    if let Some(bv) = build_ver
        && remote_main.eq_ignore_ascii_case(bv.trim())
    {
        return false;
    }

    // 2. 比较双方共有的语义版本前缀段（例如 4.2.2 vs 4.2.1）
    let common_len = r.len().min(l.len());
    for i in 0..common_len {
        if r[i] > l[i] {
            return true;
        }
        if r[i] < l[i] {
            return false;
        }
    }

    // 2.5 若主版本段完全一致，比较标准预发布后缀（0.4.0-rc.2 > 0.4.0-rc.1，0.4.0 > 0.4.0-rc.2）
    if r.len() == l.len() {
        match (
            parse_prerelease_rank(remote_main),
            parse_prerelease_rank(short_ver),
        ) {
            (None, Some(_)) => return true,
            (Some(_), None) => return false,
            (Some(rp), Some(lp)) if rp != lp => return rp > lp,
            _ => {}
        }
    }

    // 3. 若远端段数不短于本地且共有前缀完全相等、且 Cask 携带了纯数字 `,remote_build`，可直接与本地纯数字 CFBundleVersion 比对
    if r.len() >= l.len()
        && let (Some(rb), Some(bv)) = (remote_csv_build, build_ver)
        && let (Ok(rb_num), Ok(bv_num)) = (rb.parse::<u64>(), bv.trim().parse::<u64>())
    {
        return rb_num > bv_num;
    }

    // 4. 若共有前缀完全相等、且远端多了点分 build 尾段：
    if r.len() > l.len()
        && let Some(bv) = build_ver
    {
        let b = parse_nums(bv);
        if b.len() == r.len() {
            for i in 0..r.len() {
                if r[i] > b[i] {
                    return true;
                }
                if r[i] < b[i] {
                    return false;
                }
            }
            return false;
        }
        if b.len() == 1 {
            let tail_r = r[l.len()];
            let only_b = b[0];
            if tail_r == only_b {
                return false;
            }
            // 仅当远端多出的恰好是 1 个点分 build 段（排除 `5.0.9-2` 连字符修订尾缀）且双方均为 3+ 位 Build 号（>= 100）时判定真更新
            let has_hyphen_rev = remote_main.contains('-');
            if r.len() == l.len() + 1 && !has_hyphen_rev && only_b >= 100 && tail_r > only_b {
                return true;
            }
        }
    }

    false
}

/// 轻量数字分段版本比较：如 `1.10.0 > 1.9.2`（自动忽略 `-53be01da` 类 git hash / build 尾缀）。
pub fn is_newer_version(remote: &str, local: &str) -> bool {
    is_newer_than_app(remote, local, None)
}

/// 通过系统 `curl`（带超时、6 路有界并发、无数量硬截断）检测所有带 `SUFeedURL` 的第三方应用远端更新。
pub fn check_sparkle_updates_with_progress<F>(
    apps: &mut [AppEntry],
    start_id: usize,
    on_progress: F,
) -> Vec<UpdateItem>
where
    F: FnMut(usize, usize, &str) + Send,
{
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    if crate::settings::offline_checks() {
        return Vec::new();
    }

    struct SparkleCandidate {
        app_idx: usize,
        name: String,
        local_ver: String,
        local_build: Option<String>,
        icon_text: String,
        icon_color: u32,
        feed_url: String,
    }

    let candidates: Vec<SparkleCandidate> = apps
        .iter()
        .enumerate()
        .filter_map(|(idx, a)| {
            if a.new_version.is_some() || a.protected {
                return None;
            }
            let feed = a.sparkle_feed.clone()?;
            if !is_https_url(&feed) {
                return None;
            }
            Some(SparkleCandidate {
                app_idx: idx,
                name: a.name.clone(),
                local_ver: a.version.clone(),
                local_build: a.build_version.clone(),
                icon_text: a.icon_text.clone(),
                icon_color: a.icon_color,
                feed_url: feed,
            })
        })
        .collect();

    let total = candidates.len();
    if total == 0 {
        return Vec::new();
    }

    struct SparkleHit {
        app_idx: usize,
        name: String,
        local_ver: String,
        icon_text: String,
        icon_color: u32,
        remote_ver: String,
        dl_url: Option<String>,
        ed_sig: Option<String>,
        published_at: Option<i64>,
    }

    let next_idx = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let progress_cb = Mutex::new(on_progress);
    let found = Mutex::new(Vec::<SparkleHit>::new());
    let workers = total.min(6);

    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| {
                loop {
                    let i = next_idx.fetch_add(1, Ordering::Relaxed);
                    if i >= total {
                        break;
                    }
                    let cand = &candidates[i];
                    let cur_done = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if let Ok(mut cb) = progress_cb.lock() {
                        cb(cur_done, total, &cand.name);
                    }
                    if crate::settings::offline_checks() {
                        break;
                    }
                    let Ok(out) = Command::new("/usr/bin/curl")
                        .args([
                            "-fsSL",
                            "--proto",
                            "=https",
                            "--proto-redir",
                            "=https",
                            "--max-filesize",
                            "8388608",
                            "--max-time",
                            "3",
                            "--retry",
                            "0",
                            "--",
                            &cand.feed_url,
                        ])
                        .output()
                    else {
                        continue;
                    };
                    if !out.status.success() {
                        continue;
                    }
                    let xml = String::from_utf8_lossy(&out.stdout);
                    let Some((remote_ver, dl_url, ed_sig, pub_ts)) =
                        parse_appcast_latest_full(&xml)
                    else {
                        continue;
                    };
                    if is_newer_than_app(&remote_ver, &cand.local_ver, cand.local_build.as_deref())
                        && let Ok(mut guard) = found.lock()
                    {
                        let from_disp = display_installed_version(
                            &cand.local_ver,
                            cand.local_build.as_deref(),
                            &remote_ver,
                        );
                        guard.push(SparkleHit {
                            app_idx: cand.app_idx,
                            name: cand.name.clone(),
                            local_ver: from_disp,
                            icon_text: cand.icon_text.clone(),
                            icon_color: cand.icon_color,
                            remote_ver,
                            dl_url,
                            ed_sig,
                            published_at: pub_ts,
                        });
                    }
                }
            });
        }
    });

    let mut updates = Vec::new();
    for (next_id, hit) in (start_id..).zip(found.into_inner().unwrap_or_default()) {
        apps[hit.app_idx].new_version = Some(hit.remote_ver.clone());
        updates.push(UpdateItem {
            id: next_id,
            app_id: Some(apps[hit.app_idx].id),
            name: hit.name,
            package_name: None,
            icon_text: hit.icon_text,
            icon_color: hit.icon_color,
            from_version: hit.local_ver,
            to_version: hit.remote_ver,
            source: UpdateSource::Sparkle,
            is_cask: false,
            download_url: hit.dl_url,
            expected_sha512: None,
            expected_sha256: None,
            expected_ed_signature: hit.ed_sig,
            require_integrity_check: false,
            published_at: hit.published_at,
            manual_download_only: false,
            notes: crate::i18n::pick(
                "检测到 Sparkle Appcast 远端新版本",
                "New Sparkle Appcast release available",
            )
            .into(),
        });
    }

    updates
}

pub fn check_sparkle_updates(apps: &mut [AppEntry], start_id: usize) -> Vec<UpdateItem> {
    check_sparkle_updates_with_progress(apps, start_id, |_, _, _| {})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_single_segment_build_bump_and_blocks_csv_build_false_positive() {
        // AdGuard: ShortVersion=2.20.6, Build=2652 vs Remote=2.20.6.2655 -> 真更新
        assert!(is_newer_than_app("2.20.6.2655", "2.20.6", Some("2652")));
        assert_eq!(
            display_installed_version("2.20.6", Some("2652"), "2.20.6.2655"),
            "2.20.6.2652"
        );
        // Excel: ShortVersion=16.118, Build=16.118.26121439 vs Remote=16.118.26121929 -> 真更新
        assert!(is_newer_than_app(
            "16.118.26121929",
            "16.118",
            Some("16.118.26121439")
        ));
        assert_eq!(
            display_installed_version("16.118", Some("16.118.26121439"), "16.118.26121929"),
            "16.118.26121439"
        );
        // WeChat: ShortVersion=4.2.2, Build=270861 vs Cask=4.2.2.13,270861 -> 已是最新（防假阳性）
        assert!(!is_newer_than_app(
            "4.2.2.13,270861",
            "4.2.2",
            Some("270861")
        ));
        // 若未来 WeChat 同 ShortVersion 升级 Build -> 精准检出
        assert!(is_newer_than_app(
            "4.2.2.14,270900",
            "4.2.2",
            Some("270861")
        ));
        // 若本地 ShortVersion 段数更多（如本地 4.2.1 vs 远端 4.2,270900），不应因 CSV build 更高而误判降级
        assert!(!is_newer_than_app("4.2,270900", "4.2.1", Some("270861")));
        assert!(!is_newer_than_app(
            "4.2.2,270900",
            "4.2.2.1",
            Some("270861")
        ));

        // Sparkle 2 Beta channel item 应被默认通道忽略，避免 Build 6373 > 2026.11 误报
        let popclip_xml = r#"<rss><channel>
            <item>
              <sparkle:shortVersionString>2026.11</sparkle:shortVersionString>
              <sparkle:version>6285</sparkle:version>
              <enclosure url="https://pilotmoon.com/downloads/PopClip-2026.11.zip" />
            </item>
            <item>
              <sparkle:channel>Beta</sparkle:channel>
              <sparkle:shortVersionString>Build 6373</sparkle:shortVersionString>
              <sparkle:version>6373</sparkle:version>
              <enclosure url="https://pilotmoon.com/downloads/beta/PopClip-build-6373.zip" />
            </item>
        </channel></rss>"#;
        let (ver, _, _) = parse_appcast_latest_with_sig(popclip_xml).unwrap();
        assert_eq!(ver, "2026.11");

        // 预发布版本比较：rc.2 > rc.1，正式版 > rc.2，不从正式版降级到 rc
        assert!(is_newer_than_app("0.4.0-rc.2", "0.4.0-rc.1", None));
        assert!(is_newer_than_app("0.4.0", "0.4.0-rc.2", None));
        assert!(!is_newer_than_app("0.4.0-rc.2", "0.4.0", None));
        assert!(!is_newer_than_app("0.4.0-rc.1", "0.4.0-rc.2", None));
        // pubDate 解析
        let pub_xml = r#"<rss><channel><item>
            <pubDate>Thu, 31 Dec 2026 04:13:09 GMT</pubDate>
            <enclosure url="https://example.com/a.zip" sparkle:shortVersionString="2.0.0" />
        </item></channel></rss>"#;
        let (_, _, _, pub_ts) = parse_appcast_latest_full(pub_xml).unwrap();
        assert!(pub_ts.is_some());
    }
}
