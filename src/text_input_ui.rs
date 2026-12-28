use std::ops::Range;

use gpui::{
    AnyElement, Bounds, Context, ElementInputHandler, Hsla, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Pixels, Point, ShapedLine,
    SharedString, Styled, TextAlign, TextRun, UnderlineStyle, canvas, div, fill, px, size,
};

use crate::app_view::AppCycleView;
use crate::search_ime::ActiveTextSlot;
use crate::search_input::clamp_char_boundary;
use crate::text_edit::{
    TextSelection, display_byte_to_raw_byte, raw_byte_to_display_byte, word_range_at,
};

/// 缓存单个输入框最近一次渲染的 `ShapedLine` 排版结果，供鼠标命中定位与 IME 候选框定位复用。
#[derive(Clone)]
pub(crate) struct TextLayoutSnapshot {
    pub(crate) bounds: Bounds<Pixels>,
    pub(crate) scroll_x: Pixels,
    pub(crate) line: ShapedLine,
    pub(crate) masked: bool,
}

impl TextLayoutSnapshot {
    /// 将窗口坐标系下的鼠标 X 位置精确映射为原始文本中的 UTF-8 字节索引。
    pub(crate) fn index_for_mouse_x(&self, raw: &str, mouse_x: Pixels) -> usize {
        if raw.is_empty() {
            return 0;
        }
        let local_x = (mouse_x - self.bounds.origin.x + self.scroll_x).max(px(0.0));
        let disp_idx = self.line.closest_index_for_x(local_x);
        display_byte_to_raw_byte(raw, self.masked, disp_idx)
    }

    /// 计算原始文本字节偏移在窗口中的光标像素位置（用于 IME 候选词框精准贴合）。
    pub(crate) fn caret_bounds(&self, raw: &str, byte_offset: usize) -> Bounds<Pixels> {
        let disp_idx = raw_byte_to_display_byte(raw, self.masked, byte_offset);
        let caret_x = self.bounds.origin.x + self.line.x_for_index(disp_idx) - self.scroll_x;
        let clamped_x = caret_x
            .max(self.bounds.origin.x)
            .min(self.bounds.origin.x + self.bounds.size.width);
        let h = (self.bounds.size.height - px(6.0)).max(px(14.0));
        let y = self.bounds.origin.y + (self.bounds.size.height - h) / 2.0;
        Bounds::new(Point::new(clamped_x, y), size(px(1.5), h))
    }
}

pub(crate) struct TextSurfaceConfig {
    pub(crate) id: SharedString,
    pub(crate) slot: ActiveTextSlot,
    pub(crate) text: String,
    pub(crate) placeholder: String,
    pub(crate) font_size: f32,
    pub(crate) focused: bool,
    pub(crate) masked: bool,
    pub(crate) selection: TextSelection,
    pub(crate) marked_range: Option<Range<usize>>,
}

impl AppCycleView {
    /// 统一渲染原生级单行文本输入表面：
    /// - 基于 GPUI `ShapedLine` 精确绘制文本、IME 预编辑下划线、任意区间选区高亮与光标；
    /// - 自动水平滚动保证长文本输入时光标始终可见；
    /// - 完整支持单击精准定位、Shift+点击扩选、按住左键拖拽划选、双击选词与三击全选。
    pub(crate) fn render_text_surface(
        &self,
        cfg: TextSurfaceConfig,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        let slot = cfg.slot;
        let text_color = Hsla::from(p.text);
        let placeholder_color = Hsla::from(p.text_subtle);
        let selection_color = Hsla::from(p.accent_soft);
        let caret_color = Hsla::from(p.accent);
        let font_size = px(cfg.font_size);

        let ime_focus = self.focus_handle.clone();
        let ime_entity = cx.entity().clone();
        let layouts = self.text_layouts.clone();
        let scrolls = self.text_scroll_x.clone();

        let text_for_paint = cfg.text;
        let placeholder_for_paint = cfg.placeholder;
        let focused = cfg.focused;
        let masked = cfg.masked;
        let selection = cfg.selection;
        let marked_range = cfg.marked_range;

        div()
            .id(cfg.id)
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .cursor_text()
            .overflow_hidden()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.handle_text_surface_mouse_down(slot, event, window, cx);
                }),
            )
            .on_mouse_move(
                cx.listener(move |this, event: &MouseMoveEvent, _window, cx| {
                    this.handle_text_surface_mouse_move(event, cx);
                }),
            )
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        if focused {
                            window.handle_input(
                                &ime_focus,
                                ElementInputHandler::new(bounds, ime_entity.clone()),
                                cx,
                            );
                        }

                        let font = window.text_style().font();
                        let display_text: String = if text_for_paint.is_empty() {
                            placeholder_for_paint.clone()
                        } else if masked {
                            "•".repeat(text_for_paint.chars().count())
                        } else {
                            text_for_paint.clone()
                        };

                        let is_placeholder = text_for_paint.is_empty();
                        let runs = if is_placeholder {
                            vec![TextRun {
                                len: display_text.len(),
                                font: font.clone(),
                                color: placeholder_color,
                                background_color: None,
                                underline: None,
                                strikethrough: None,
                            }]
                        } else if focused && let Some(ref marked) = marked_range {
                            let ms =
                                raw_byte_to_display_byte(&text_for_paint, masked, marked.start);
                            let me = raw_byte_to_display_byte(&text_for_paint, masked, marked.end)
                                .max(ms)
                                .min(display_text.len());
                            let mut runs = Vec::with_capacity(3);
                            if ms > 0 {
                                runs.push(TextRun {
                                    len: ms,
                                    font: font.clone(),
                                    color: text_color,
                                    background_color: None,
                                    underline: None,
                                    strikethrough: None,
                                });
                            }
                            if me > ms {
                                runs.push(TextRun {
                                    len: me - ms,
                                    font: font.clone(),
                                    color: text_color,
                                    background_color: None,
                                    underline: Some(UnderlineStyle {
                                        color: Some(caret_color),
                                        thickness: px(1.5),
                                        wavy: false,
                                    }),
                                    strikethrough: None,
                                });
                            }
                            if me < display_text.len() {
                                runs.push(TextRun {
                                    len: display_text.len() - me,
                                    font: font.clone(),
                                    color: text_color,
                                    background_color: None,
                                    underline: None,
                                    strikethrough: None,
                                });
                            }
                            if runs.is_empty() {
                                runs.push(TextRun {
                                    len: display_text.len(),
                                    font: font.clone(),
                                    color: text_color,
                                    background_color: None,
                                    underline: None,
                                    strikethrough: None,
                                });
                            }
                            runs
                        } else {
                            vec![TextRun {
                                len: display_text.len(),
                                font: font.clone(),
                                color: text_color,
                                background_color: None,
                                underline: None,
                                strikethrough: None,
                            }]
                        };

                        let shaped = window.text_system().shape_line(
                            SharedString::from(display_text),
                            font_size,
                            &runs,
                            None,
                        );

                        let head_disp = if is_placeholder {
                            0
                        } else {
                            raw_byte_to_display_byte(&text_for_paint, masked, selection.head)
                        };
                        let head_x = shaped.x_for_index(head_disp);

                        // 保持活动光标位于可视区域内（横向滚动）
                        let mut scroll_x = if is_placeholder {
                            px(0.0)
                        } else {
                            scrolls.borrow().get(&slot).copied().unwrap_or(px(0.0))
                        };
                        let visible_w = (bounds.size.width - px(4.0)).max(px(1.0));
                        if !is_placeholder {
                            if head_x < scroll_x {
                                scroll_x = head_x;
                            } else if head_x > scroll_x + visible_w {
                                scroll_x = head_x - visible_w;
                            }
                            let max_scroll = (shaped.width - visible_w).max(px(0.0));
                            scroll_x = scroll_x.clamp(px(0.0), max_scroll);
                        }
                        scrolls.borrow_mut().insert(slot, scroll_x);

                        // 绘制任意区间选区高亮背景
                        let sel_h = (font_size + px(5.0)).min(bounds.size.height);
                        let sel_y = bounds.origin.y + (bounds.size.height - sel_h) / 2.0;
                        if focused && !is_placeholder && !selection.is_empty() {
                            let r = selection.range();
                            let start_x = shaped.x_for_index(raw_byte_to_display_byte(
                                &text_for_paint,
                                masked,
                                r.start,
                            ));
                            let end_x = shaped.x_for_index(raw_byte_to_display_byte(
                                &text_for_paint,
                                masked,
                                r.end,
                            ));
                            let left = (bounds.origin.x + start_x - scroll_x).max(bounds.origin.x);
                            let right = (bounds.origin.x + end_x - scroll_x)
                                .min(bounds.origin.x + bounds.size.width);
                            if right > left {
                                window.paint_quad(
                                    fill(
                                        Bounds::new(
                                            Point::new(left, sel_y),
                                            size(right - left, sel_h),
                                        ),
                                        selection_color,
                                    )
                                    .corner_radii(px(3.0)),
                                );
                            }
                        }

                        // 绘制文本（垂直居中）
                        let line_height = bounds.size.height;
                        let origin = Point::new(bounds.origin.x - scroll_x, bounds.origin.y);
                        let _ =
                            shaped.paint(origin, line_height, TextAlign::Left, None, window, cx);

                        // 绘制活动光标（仅在聚焦且无选区且非 IME 预编辑时绘制竖线）
                        if focused && selection.is_empty() && marked_range.is_none() {
                            let caret_x = if is_placeholder {
                                bounds.origin.x
                            } else {
                                bounds.origin.x + head_x - scroll_x
                            };
                            let caret_h = (font_size + px(3.0)).min(bounds.size.height - px(4.0));
                            let caret_y = bounds.origin.y + (bounds.size.height - caret_h) / 2.0;
                            if caret_x >= bounds.origin.x - px(1.0)
                                && caret_x <= bounds.origin.x + bounds.size.width + px(1.0)
                            {
                                window.paint_quad(fill(
                                    Bounds::new(
                                        Point::new(caret_x, caret_y),
                                        size(px(1.5), caret_h.max(px(12.0))),
                                    ),
                                    caret_color,
                                ));
                            }
                        }

                        layouts.borrow_mut().insert(
                            slot,
                            TextLayoutSnapshot {
                                bounds,
                                scroll_x,
                                line: shaped,
                                masked,
                            },
                        );
                    },
                )
                .w_full()
                .h_full(),
            )
            .into_any_element()
    }

    pub(crate) fn handle_text_surface_mouse_down(
        &mut self,
        slot: ActiveTextSlot,
        event: &MouseDownEvent,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        self.activate_text_slot(slot, window, cx);
        let raw = self.active_query().to_string();
        let clicked_idx = self
            .text_layouts
            .borrow()
            .get(&slot)
            .map(|snap| snap.index_for_mouse_x(&raw, event.position.x))
            .unwrap_or(raw.len());
        let clicked_idx = clamp_char_boundary(&raw, clicked_idx);

        if event.click_count >= 3 {
            // 三击全选
            if !raw.is_empty() {
                self.set_active_selection(
                    slot,
                    TextSelection {
                        anchor: 0,
                        head: raw.len(),
                    },
                );
            }
            self.dragging_text_slot = None;
        } else if event.click_count == 2 {
            // 双击选词
            let r = word_range_at(&raw, clicked_idx);
            self.set_active_selection(
                slot,
                TextSelection {
                    anchor: r.start,
                    head: r.end,
                },
            );
            self.dragging_text_slot = None;
        } else if event.modifiers.shift {
            // Shift + 单击：从原 anchor 扩选到点击位置
            let cur_sel = self.selection_for_slot(slot);
            self.set_active_selection(
                slot,
                TextSelection {
                    anchor: cur_sel.anchor,
                    head: clicked_idx,
                },
            );
            self.dragging_text_slot = Some(slot);
        } else {
            // 单击：精准定位光标并开启拖拽划选
            self.set_active_selection(slot, TextSelection::collapsed(clicked_idx));
            self.dragging_text_slot = Some(slot);
        }
        window.notify_text_input_changed(&self.focus_handle);
        cx.stop_propagation();
        cx.notify();
    }

    pub(crate) fn handle_text_surface_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        cx: &mut Context<Self>,
    ) {
        let Some(slot) = self.dragging_text_slot else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.dragging_text_slot = None;
            return;
        }
        if self.active_text_slot() != Some(slot) {
            self.dragging_text_slot = None;
            return;
        }
        let raw = self.active_query().to_string();
        let Some(new_head) = self
            .text_layouts
            .borrow()
            .get(&slot)
            .map(|snap| snap.index_for_mouse_x(&raw, event.position.x))
        else {
            return;
        };
        let cur_sel = self.selection_for_slot(slot);
        if cur_sel.head != new_head {
            self.set_active_selection(
                slot,
                TextSelection {
                    anchor: cur_sel.anchor,
                    head: new_head,
                },
            );
            cx.notify();
        }
    }
}
