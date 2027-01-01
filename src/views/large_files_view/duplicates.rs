use std::collections::HashMap;

use appcycle_core::format_size;
use appcycle_core::i18n::pick_for;
use appcycle_core::large_files::duplicates::{
    DuplicateFileGroup, format_duplicate_groups_markdown, total_duplicate_reclaimable_bytes,
    visible_duplicate_groups,
};
use appcycle_core::process::copy_to_clipboard;
use gpui::{
    Context, Div, FontWeight, InteractiveElement, ParentElement, StatefulInteractiveElement,
    Styled, div, px,
};

use super::actions::visible_large_file_items;
use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale};
use crate::theme::Palette;
use crate::ui::{badge, card};
use crate::views::roadmap_state::LargeFilesUiState;

/// 单条大文件对应的重复分组索引信息。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DuplicateLookup {
    pub group_id: usize,
    pub is_keep: bool,
}

/// 构建 `abs_path -> DuplicateLookup` 映射，便于列表行 O(1) 渲染微徽章。
pub(super) fn build_duplicate_lookup(
    groups: &[DuplicateFileGroup],
) -> HashMap<String, DuplicateLookup> {
    let mut map = HashMap::new();
    for group in groups {
        map.insert(
            group.keep_path.clone(),
            DuplicateLookup {
                group_id: group.group_id,
                is_keep: true,
            },
        );
        for redundant in &group.redundant_paths {
            map.insert(
                redundant.clone(),
                DuplicateLookup {
                    group_id: group.group_id,
                    is_keep: false,
                },
            );
        }
    }
    map
}

fn actionable_duplicates(st: &LargeFilesUiState) -> Vec<DuplicateFileGroup> {
    let Some(report) = &st.report else {
        return Vec::new();
    };
    if st.loading || st.removing {
        return Vec::new();
    }
    visible_duplicate_groups(&report.duplicate_groups, &visible_large_file_items(st))
}

/// 只勾选可见副本，同时取消对应组的保留项，其他手动选择不受影响。
pub(super) fn apply_select_redundant_duplicates(
    st: &mut LargeFilesUiState,
) -> Option<(usize, usize, u64)> {
    let groups = actionable_duplicates(st);
    if groups.is_empty() {
        return None;
    }

    let mut redundant_count = 0usize;
    for group in &groups {
        st.selected_paths.remove(&group.keep_path);
        for path in &group.redundant_paths {
            st.selected_paths.insert(path.clone());
            redundant_count += 1;
        }
    }

    let reclaimable = total_duplicate_reclaimable_bytes(&groups);
    Some((groups.len(), redundant_count, reclaimable))
}

/// 渲染列表行内「重复 #N · 最新保留 / 冗余副本」微徽章。
pub(super) fn render_duplicate_row_badge(info: DuplicateLookup, loc: Locale, p: Palette) -> Div {
    let (label, bg, fg) = if info.is_keep {
        let text = match loc {
            Locale::ZhHans => format!("重复 #{} · 最新保留", info.group_id),
            Locale::En => format!("Dup #{} · Keep Newest", info.group_id),
        };
        (text, p.success_soft, p.success)
    } else {
        let text = match loc {
            Locale::ZhHans => format!("重复 #{} · 冗余副本", info.group_id),
            Locale::En => format!("Dup #{} · Redundant", info.group_id),
        };
        (text, p.warning_soft, p.warning)
    };
    badge(label, bg, fg)
}

/// 渲染筛选栏下方的紧凑高质感「重复大文件摘要横幅」。
pub(super) fn render_duplicate_summary_banner(
    groups: &[DuplicateFileGroup],
    loc: Locale,
    p: Palette,
    cx: &mut Context<AppCycleView>,
) -> Div {
    let group_count = groups.len();
    let redundant_count: usize = groups.iter().map(|g| g.redundant_paths.len()).sum();
    let reclaimable_str = format_size(total_duplicate_reclaimable_bytes(groups));

    let title_text = match loc {
        Locale::ZhHans => format!(
            "发现 {group_count} 组重复副本 · 共 {redundant_count} 个冗余文件 · 可释放 {reclaimable_str}"
        ),
        Locale::En => format!(
            "{group_count} duplicate groups · {redundant_count} redundant files · {reclaimable_str} reclaimable"
        ),
    };
    let subtitle_text = pick_for(
        loc,
        "仅选可见副本，每组保留最新",
        "Select visible copies only. Keep the newest file in each group.",
    );

    let select_redundant_btn = div()
        .id("btn-lf-select-redundant")
        .cursor_pointer()
        .px(px(11.0))
        .py(px(6.0))
        .rounded(px(8.0))
        .bg(p.warning_soft)
        .border_1()
        .border_color(p.warning)
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.warning)
        .on_click(cx.listener(|this, _, _, cx| this.select_redundant_duplicates_action(cx)))
        .child(pick_for(loc, "勾选冗余", "Select Redundant"));

    let copy_dup_btn = div()
        .id("btn-lf-copy-duplicates")
        .cursor_pointer()
        .px(px(11.0))
        .py(px(6.0))
        .rounded(px(8.0))
        .bg(p.surface_elevated)
        .border_1()
        .border_color(p.border_strong)
        .text_size(px(12.0))
        .text_color(p.text)
        .on_click(cx.listener(|this, _, _, cx| this.copy_duplicate_large_files_markdown_action(cx)))
        .child(pick_for(loc, "复制分组", "Copy Duplicates"));

    card(p)
        .px(px(14.0))
        .py(px(10.0))
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            div()
                .flex_1()
                .min_w(px(220.0))
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        .child(badge(
                            pick_for(loc, "精确重复侦测", "Exact Duplicates"),
                            p.warning_soft,
                            p.warning,
                        ))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(title_text),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(p.text_muted)
                        .child(subtitle_text),
                ),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .child(select_redundant_btn)
                .child(copy_dup_btn),
        )
}

impl AppCycleView {
    pub(super) fn select_redundant_duplicates_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let Some((groups, redundant, bytes)) =
            apply_select_redundant_duplicates(&mut self.roadmap.large_files)
        else {
            return;
        };
        let size_str = format_size(bytes);
        let msg = match loc {
            Locale::ZhHans => format!(
                "已勾选 {groups} 组共 {redundant} 个可见副本，预计可释放 {size_str}"
            ),
            Locale::En => format!(
                "Selected {redundant} visible copies in {groups} groups ({size_str} reclaimable)"
            ),
        };
        self.set_toast(msg, cx);
        cx.notify();
    }

    pub(super) fn copy_duplicate_large_files_markdown_action(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let Some(report) = self.roadmap.large_files.report.as_ref() else {
            self.set_toast(
                pick_for(loc, "请先扫描大文件", "Scan large files first"),
                cx,
            );
            return;
        };
        let groups = actionable_duplicates(&self.roadmap.large_files);
        if groups.is_empty() {
            return;
        }
        let md = format_duplicate_groups_markdown(&report.items, &groups, loc);
        match copy_to_clipboard(&md) {
            Ok(()) => self.set_toast(
                pick_for(
                    loc,
                    "已复制重复大文件清单（Markdown）",
                    "Copied duplicate large files list (Markdown)",
                ),
                cx,
            ),
            Err(e) => self.set_toast(
                format!(
                    "{}: {e}",
                    pick_for(loc, "复制重复清单失败", "Failed to copy duplicate list")
                ),
                cx,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::large_files::{LargeFileItem, LargeFileKind, LargeFilesReport};

    #[test]
    fn select_redundant_duplicates_selects_redundant_and_unselects_keep_paths() {
        crate::views::large_files_view::hotspots::reset_hotspot_filters();
        let keep1 = "/Users/demo/Downloads/model-v2.gguf".to_string();
        let dup1_a = "/Users/demo/Desktop/model-v2.gguf".to_string();
        let dup1_b = "/Users/demo/Documents/model-v2.gguf".to_string();
        let keep2 = "/Users/demo/Downloads/installer.dmg".to_string();
        let dup2_a = "/Users/demo/Desktop/installer.dmg".to_string();
        let unrelated = "/Users/demo/Movies/clip.mp4".to_string();

        let groups = vec![
            DuplicateFileGroup {
                group_id: 1,
                size_bytes: 1_000_000,
                paths: vec![keep1.clone(), dup1_a.clone(), dup1_b.clone()],
                keep_path: keep1.clone(),
                redundant_paths: vec![dup1_a.clone(), dup1_b.clone()],
                reclaimable_bytes: 2_000_000,
            },
            DuplicateFileGroup {
                group_id: 2,
                size_bytes: 500_000,
                paths: vec![keep2.clone(), dup2_a.clone()],
                keep_path: keep2.clone(),
                redundant_paths: vec![dup2_a.clone()],
                reclaimable_bytes: 500_000,
            },
        ];

        let mut items = Vec::new();
        for group in &groups {
            for path in &group.paths {
                items.push(LargeFileItem {
                    id: items.len(),
                    name: path.clone(),
                    path: path.clone(),
                    abs_path: path.clone(),
                    kind: LargeFileKind::Other,
                    size_bytes: group.size_bytes,
                    age_days: 1,
                    age_label: String::new(),
                    selected: false,
                });
            }
        }
        let mut st = LargeFilesUiState {
            report: Some(LargeFilesReport {
                items,
                duplicate_groups: groups.clone(),
                ..Default::default()
            }),
            ..Default::default()
        };
        // Simulate user accidentally pre-selecting a keep_path and an unrelated file.
        st.selected_paths.insert(keep1.clone());
        st.selected_paths.insert(unrelated.clone());

        st.removing = true;
        assert_eq!(apply_select_redundant_duplicates(&mut st), None);
        assert!(st.selected_paths.contains(&keep1));
        st.removing = false;
        let summary = apply_select_redundant_duplicates(&mut st).expect("has duplicate groups");
        assert_eq!(summary, (2, 3, 2_500_000));

        assert!(!st.selected_paths.contains(&keep1));
        assert!(!st.selected_paths.contains(&keep2));
        assert!(st.selected_paths.contains(&dup1_a));
        assert!(st.selected_paths.contains(&dup1_b));
        assert!(st.selected_paths.contains(&dup2_a));
        assert!(st.selected_paths.contains(&unrelated));

        let lookup = build_duplicate_lookup(&groups);
        assert_eq!(
            lookup.get(&keep1),
            Some(&DuplicateLookup {
                group_id: 1,
                is_keep: true
            })
        );
        assert_eq!(
            lookup.get(&dup1_a),
            Some(&DuplicateLookup {
                group_id: 1,
                is_keep: false
            })
        );
        assert_eq!(
            lookup.get(&dup2_a),
            Some(&DuplicateLookup {
                group_id: 2,
                is_keep: false
            })
        );
        assert_eq!(lookup.get(&unrelated), None);
    }

    #[test]
    fn select_redundant_duplicates_returns_none_when_empty() {
        let mut st = LargeFilesUiState::default();
        assert_eq!(apply_select_redundant_duplicates(&mut st), None);

        st.report = Some(LargeFilesReport::default());
        assert_eq!(apply_select_redundant_duplicates(&mut st), None);
    }
}
