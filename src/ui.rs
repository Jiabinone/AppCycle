use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{
    AnyElement, Div, ImageCacheError, ImageSource, ImgResourceLoader, IntoElement, ParentElement,
    Resource, Rgba, SharedString, Styled, StyledImage, div, img, px, rgb,
};

use crate::theme::Palette;

pub fn app_icon_badge(text: String, color_hex: u32, size_px: f32) -> Div {
    let radius = (size_px * 0.24).round();
    div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .w(px(size_px))
        .h(px(size_px))
        .rounded(px(radius))
        .bg(rgb(color_hex))
        .text_color(rgb(0xffffff))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_size(px((size_px * 0.36).max(11.0)))
        .child(text)
}

pub fn app_icon(
    png_path: Option<PathBuf>,
    fallback_text: String,
    color_hex: u32,
    size_px: f32,
) -> AnyElement {
    if let Some(path) = png_path
        && path.is_file()
    {
        let resource = Resource::Path(Arc::<Path>::from(path));
        let source = ImageSource::Custom(Arc::new(move |window, cx| {
            match window.use_asset::<ImgResourceLoader>(&resource, cx) {
                Some(Ok(data)) => Some(Ok(data)),
                Some(Err(err)) => Some(Err(err)),
                // While the PNG decodes asynchronously, immediately show the monogram
                // fallback instead of leaving an empty box during GPUI's LOADING_DELAY.
                // `use_asset` still triggers a repaint once decoding finishes.
                None => Some(Err(ImageCacheError::Asset(SharedString::new_static(
                    "icon loading",
                )))),
            }
        }));
        return img(source)
            .w(px(size_px))
            .h(px(size_px))
            .flex_shrink_0()
            .with_fallback(move || {
                app_icon_badge(fallback_text.clone(), color_hex, size_px).into_any_element()
            })
            .into_any_element();
    }
    app_icon_badge(fallback_text, color_hex, size_px).into_any_element()
}

pub fn badge(label: impl Into<String>, bg: Rgba, fg: Rgba) -> Div {
    div()
        .flex_shrink_0()
        .px(px(7.0))
        .py(px(2.0))
        .rounded(px(6.0))
        .bg(bg)
        .text_color(fg)
        .text_size(px(11.0))
        .font_weight(gpui::FontWeight::MEDIUM)
        .child(label.into())
}

pub fn divider_h(p: Palette) -> Div {
    div().w_full().h(px(1.0)).bg(p.border)
}

pub fn card(p: Palette) -> Div {
    div()
        .rounded(px(12.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
}

pub fn checkbox(checked: bool, p: Palette) -> Div {
    let base = div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .w(px(16.0))
        .h(px(16.0))
        .rounded(px(4.0))
        .border_1();
    if checked {
        base.bg(p.accent)
            .border_color(p.accent)
            .text_color(rgb(0xffffff))
            .text_size(px(11.0))
            .font_weight(gpui::FontWeight::BOLD)
            .child("✓")
    } else {
        base.bg(p.surface_elevated).border_color(p.border_strong)
    }
}

pub fn toggle_switch(enabled: bool, locked: bool, p: Palette) -> Div {
    let track_bg = if locked {
        p.track
    } else if enabled {
        p.accent
    } else {
        p.track
    };

    let knob = div().w(px(16.0)).h(px(16.0)).rounded_full().bg(if locked {
        p.text_subtle
    } else {
        rgb(0xffffff)
    });

    let mut track = div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .w(px(36.0))
        .h(px(20.0))
        .px(px(2.0))
        .rounded_full()
        .bg(track_bg);
    if enabled {
        track = track.justify_end();
    } else {
        track = track.justify_start();
    }
    track.child(knob)
}

pub fn progress_bar(ratio: f32, fill: Rgba, p: Palette, height_px: f32) -> Div {
    let clamped = ratio.clamp(0.0, 1.0);
    div()
        .w_full()
        .h(px(height_px))
        .rounded_full()
        .bg(p.track)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(gpui::relative(clamped))
                .rounded_full()
                .bg(fill),
        )
}

pub fn section_header(
    title: &'static str,
    subtitle: String,
    right: Option<AnyElement>,
    p: Palette,
) -> Div {
    let mut row = div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(20.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(p.text_muted)
                        .child(subtitle),
                ),
        );
    if let Some(el) = right {
        row = row.child(el);
    }
    row
}
