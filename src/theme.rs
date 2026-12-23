use gpui::{Rgba, rgb, rgba};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg: Rgba,
    pub sidebar: Rgba,
    pub surface: Rgba,
    pub surface_elevated: Rgba,
    pub surface_hover: Rgba,
    pub surface_selected: Rgba,
    pub border: Rgba,
    pub border_strong: Rgba,
    pub text: Rgba,
    pub text_muted: Rgba,
    pub text_subtle: Rgba,
    pub accent: Rgba,
    pub accent_soft: Rgba,
    pub accent_text: Rgba,
    pub success: Rgba,
    pub success_soft: Rgba,
    pub warning: Rgba,
    pub warning_soft: Rgba,
    pub danger: Rgba,
    pub danger_soft: Rgba,
    pub overlay: Rgba,
    pub track: Rgba,
}

impl Palette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self {
                bg: rgb(0x111216),
                sidebar: rgb(0x16181e),
                surface: rgb(0x1b1e25),
                surface_elevated: rgb(0x21252e),
                surface_hover: rgb(0x232833),
                surface_selected: rgb(0x263144),
                border: rgba(0xffffff14),
                border_strong: rgba(0xffffff24),
                text: rgb(0xf1f5f9),
                text_muted: rgb(0x9aa4b2),
                text_subtle: rgb(0x6c7586),
                accent: rgb(0x3b82f6),
                accent_soft: rgba(0x3b82f626),
                accent_text: rgb(0x93c5fd),
                success: rgb(0x22c55e),
                success_soft: rgba(0x22c55e24),
                warning: rgb(0xf59e0b),
                warning_soft: rgba(0xf59e0b24),
                danger: rgb(0xef4444),
                danger_soft: rgba(0xef444424),
                overlay: rgba(0x00000088),
                track: rgba(0xffffff16),
            },
            ThemeMode::Light => Self {
                bg: rgb(0xf4f5f8),
                sidebar: rgb(0xeaebf0),
                surface: rgb(0xffffff),
                surface_elevated: rgb(0xf9fafb),
                surface_hover: rgb(0xefeff4),
                surface_selected: rgb(0xe2ecfd),
                border: rgba(0x0f172a14),
                border_strong: rgba(0x0f172a26),
                text: rgb(0x0f172a),
                text_muted: rgb(0x525d6d),
                text_subtle: rgb(0x7c8696),
                accent: rgb(0x2563eb),
                accent_soft: rgba(0x2563eb1a),
                accent_text: rgb(0x1d4ed8),
                success: rgb(0x16a34a),
                success_soft: rgba(0x16a34a1a),
                warning: rgb(0xd97706),
                warning_soft: rgba(0xd977061a),
                danger: rgb(0xdc2626),
                danger_soft: rgba(0xdc26261a),
                overlay: rgba(0x0f172a66),
                track: rgba(0x0f172a14),
            },
        }
    }
}
