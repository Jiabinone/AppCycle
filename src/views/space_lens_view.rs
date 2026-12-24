use appcycle_core::space_lens::{
    delete_space_entry, preset_space_roots, scan_space_directory, space_breadcrumbs,
};
use appcycle_core::trash::reveal_in_finder;
use appcycle_core::{HistoryKind, format_size};
use gpui::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::ui::{badge, card, progress_bar};
use crate::views::roadmap_state::PendingRoadmapConfirm;

impl AppCycleView {
    pub(crate) fn trigger_space_scan(&mut self, root_path: String, cx: &mut Context<Self>) {
        if self.roadmap.space.loading {
            return;
        }
        self.roadmap.space.loading = true;
        self.roadmap.space.current_root = root_path.clone();
        self.roadmap.space.error = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { scan_space_directory(&root_path) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.space.loading = false;
                match res {
                    Ok(snap) => {
                        view.roadmap.space.current_root = snap.root_path.clone();
                        view.roadmap.space.snapshot = Some(snap);
                    }
                    Err(e) => {
                        view.roadmap.space.error = Some(e);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn trigger_space_delete(
        &mut self,
        target_path: String,
        size_bytes: u64,
        cx: &mut Context<Self>,
    ) {
        let use_trash = self.settings.use_trash;
        let cur_root = self.roadmap.space.current_root.clone();
        cx.spawn(async move |this, cx| {
            let p_del = target_path.clone();
            let res = cx
                .background_executor()
                .spawn(async move { delete_space_entry(&p_del, use_trash) })
                .await;
            let _ = this.update(cx, |view, cx| match res {
                Ok(()) => {
                    view.reclaimed_total_bytes =
                        view.reclaimed_total_bytes.saturating_add(size_bytes);
                    view.volume_space = appcycle_core::fs_utils::root_volume_space();
                    view.push_history(
                        HistoryKind::Clean,
                        "空间透视清理".into(),
                        target_path.clone(),
                        Some(format!("-{}", format_size(size_bytes))),
                    );
                    view.set_toast(
                        format!(
                            "已{} {}（释放 {}）",
                            if use_trash {
                                "移入废纸篓"
                            } else {
                                "永久删除"
                            },
                            target_path,
                            format_size(size_bytes)
                        ),
                        cx,
                    );
                    if !cur_root.is_empty() {
                        view.trigger_space_scan(cur_root, cx);
                    }
                }
                Err(e) => view.set_toast(e, cx),
            });
        })
        .detach();
    }

    pub(crate) fn render_space_lens_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.p();
        let st = &self.roadmap.space;
        let presets = preset_space_roots();
        let cur_root = if st.current_root.is_empty() {
            "~".to_string()
        } else {
            st.current_root.clone()
        };
        let crumbs = space_breadcrumbs(&cur_root);

        let treemap_blocks = st.snapshot.as_ref().map(|snap| {
            let top: Vec<_> = snap.entries.iter().take(8).cloned().collect();
            let top_sum: f32 = top.iter().map(|e| e.ratio.max(0.05)).sum::<f32>().max(0.01);
            div().flex().flex_col().gap(px(8.0)).child(
                div()
                    .w_full()
                    .h(px(72.0))
                    .rounded(px(10.0))
                    .overflow_hidden()
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .gap(px(2.0))
                    .bg(p.bg)
                    .children(top.into_iter().enumerate().map(|(i, e)| {
                        let weight = (e.ratio.max(0.05) / top_sum).max(0.06);
                        let pct = (e.ratio * 100.0).round() as u32;
                        let next_path = e.path.clone();
                        let is_dir = e.is_dir;
                        div()
                            .id(("tm-block", i))
                            .flex_grow(weight)
                            .min_w(px(52.0))
                            .h_full()
                            .p(px(8.0))
                            .bg(rgb(e.color))
                            .cursor_pointer()
                            .flex()
                            .flex_col()
                            .justify_between()
                            .overflow_hidden()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if is_dir {
                                    this.trigger_space_scan(next_path.clone(), cx);
                                } else {
                                    let _ = reveal_in_finder(&next_path);
                                }
                            }))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xffffff))
                                    .overflow_hidden()
                                    .child(e.name),
                            )
                            .child(
                                div()
                                    .text_size(px(10.0))
                                    .text_color(rgb(0xf1f5f9))
                                    .child(format!("{} · {}%", format_size(e.size_bytes), pct)),
                            )
                    })),
            )
        });

        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                card(p)
                    .p(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(6.0))
                                    .children(presets.into_iter().enumerate().map(|(i, (lbl, rp))| {
                                        let active = cur_root == rp;
                                        let rp_c = rp.clone();
                                        div()
                                            .id(("space-preset", i))
                                            .cursor_pointer()
                                            .px(px(9.0))
                                            .py(px(4.0))
                                            .rounded_full()
                                            .border_1()
                                            .border_color(if active { p.accent } else { p.border })
                                            .bg(if active { p.accent_soft } else { p.surface })
                                            .text_size(px(11.0))
                                            .text_color(if active {
                                                p.accent_text
                                            } else {
                                                p.text_muted
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.trigger_space_scan(rp_c.clone(), cx);
                                            }))
                                            .child(lbl)
                                    })),
                            )
                            .child(
                                div()
                                    .id("btn-space-refresh")
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(8.0))
                                    .bg(p.surface_elevated)
                                    .border_1()
                                    .border_color(p.border_strong)
                                    .text_size(px(11.0))
                                    .text_color(p.text)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let r = if this.roadmap.space.current_root.is_empty() {
                                            "~".into()
                                        } else {
                                            this.roadmap.space.current_root.clone()
                                        };
                                        this.trigger_space_scan(r, cx);
                                    }))
                                    .child(if st.loading { "分析中…" } else { "重新分析" }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(4.0))
                            .children(crumbs.into_iter().enumerate().map(|(i, (name, path))| {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .children((i > 0).then(|| {
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(p.text_subtle)
                                            .child("/")
                                    }))
                                    .child(
                                        div()
                                            .id(("space-crumb", i))
                                            .cursor_pointer()
                                            .px(px(6.0))
                                            .py(px(2.0))
                                            .rounded(px(5.0))
                                            .bg(p.surface_elevated)
                                            .text_size(px(11.0))
                                            .text_color(p.text)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.trigger_space_scan(path.clone(), cx);
                                            }))
                                            .child(name),
                                    )
                            }))
                            .children(st.snapshot.as_ref().map(|snap| {
                                div()
                                    .ml(px(8.0))
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.accent_text)
                                    .child(format!(
                                        "当前目录总计：{}（{} 项）",
                                        format_size(snap.total_bytes),
                                        snap.entries.len()
                                    ))
                            })),
                    )
                    .children(treemap_blocks),
            )
            .child(
                div()
                    .id("space-list-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .children(if st.loading {
                        vec![
                            card(p)
                                .p(px(28.0))
                                .flex()
                                .justify_center()
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(p.text_muted)
                                        .child("正在并行计算目录真实物理空间占比…"),
                                )
                                .into_any_element(),
                        ]
                    } else if let Some(ref err) = st.error {
                        vec![
                            card(p)
                                .p(px(24.0))
                                .child(div().text_size(px(12.0)).text_color(p.danger).child(err.clone()))
                                .into_any_element(),
                        ]
                    } else if let Some(ref snap) = st.snapshot {
                        snap.entries
                            .iter()
                            .take(60)
                            .enumerate()
                            .map(|(i, e)| {
                                let path_drill = e.path.clone();
                                let path_finder = e.path.clone();
                                let path_del = e.path.clone();
                                let sz = e.size_bytes;
                                let is_dir = e.is_dir;
                                div()
                                    .id(("space-row", i))
                                    .px(px(12.0))
                                    .py(px(8.0))
                                    .rounded(px(9.0))
                                    .bg(p.surface)
                                    .border_1()
                                    .border_color(p.border)
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(10.0))
                                            .child(
                                                div()
                                                    .id(("space-open", i))
                                                    .cursor_pointer()
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.0))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if is_dir {
                                                            this.trigger_space_scan(
                                                                path_drill.clone(),
                                                                cx,
                                                            );
                                                        } else {
                                                            let _ = reveal_in_finder(&path_drill);
                                                        }
                                                    }))
                                                    .child(
                                                        div()
                                                            .w(px(8.0))
                                                            .h(px(8.0))
                                                            .rounded_full()
                                                            .bg(rgb(e.color)),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_size(px(12.0))
                                                            .font_weight(FontWeight::MEDIUM)
                                                            .text_color(p.text)
                                                            .child(if e.is_dir {
                                                                format!("{}/", e.name)
                                                            } else {
                                                                e.name.clone()
                                                            }),
                                                    )
                                                    .children(e.protected.then(|| {
                                                        badge(
                                                            "系统保护",
                                                            p.surface_elevated,
                                                            p.text_subtle,
                                                        )
                                                    })),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(8.0))
                                                    .child(
                                                        div()
                                                            .text_size(px(12.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(p.text)
                                                            .child(format_size(e.size_bytes)),
                                                    )
                                                    .child(
                                                        div()
                                                            .id(("space-finder", i))
                                                            .cursor_pointer()
                                                            .px(px(7.0))
                                                            .py(px(2.0))
                                                            .rounded(px(5.0))
                                                            .bg(p.surface_elevated)
                                                            .text_size(px(10.0))
                                                            .text_color(p.text_muted)
                                                            .on_click(cx.listener(
                                                                move |_, _, _, _| {
                                                                    let _ = reveal_in_finder(
                                                                        &path_finder,
                                                                    );
                                                                },
                                                            ))
                                                            .child("Finder"),
                                                    )
                                                    .children((!e.protected).then(|| {
                                                        div()
                                                            .id(("space-del", i))
                                                            .cursor_pointer()
                                                            .px(px(7.0))
                                                            .py(px(2.0))
                                                            .rounded(px(5.0))
                                                            .bg(p.danger_soft)
                                                            .text_size(px(10.0))
                                                            .text_color(p.danger)
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.roadmap.pending_confirm =
                                                                        Some(
                                                                            PendingRoadmapConfirm::SpaceDelete {
                                                                                path: path_del
                                                                                    .clone(),
                                                                                size_bytes: sz,
                                                                            },
                                                                        );
                                                                    cx.notify();
                                                                },
                                                            ))
                                                            .child(if self.settings.use_trash {
                                                                "移入废纸篓"
                                                            } else {
                                                                "永久删除"
                                                            })
                                                    })),
                                            ),
                                    )
                                    .child(progress_bar(e.ratio.max(0.01), rgb(e.color), p, 4.0))
                                    .into_any_element()
                            })
                            .collect()
                    } else {
                        vec![
                            card(p)
                                .p(px(24.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(p.text_muted)
                                        .child("点击上方任意目录胶囊开始空间透视分析，点击色块或文件夹可逐层下钻。"),
                                )
                                .into_any_element(),
                        ]
                    }),
            )
    }
}
