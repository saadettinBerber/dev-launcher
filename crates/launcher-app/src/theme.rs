use gpui_kit::{
    App, Hsla,
    component::{Theme, ThemeMode},
    rgb,
};
use launcher_catalog::{ThemePreference, ToolKind};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentPreset {
    Blue,
    Emerald,
    Amber,
    Coral,
    Purple,
    Graphite,
}

impl AccentPreset {
    pub const ALL: &'static [Self] = &[
        Self::Blue,
        Self::Emerald,
        Self::Amber,
        Self::Coral,
        Self::Purple,
        Self::Graphite,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Blue => "blue",
            Self::Emerald => "emerald",
            Self::Amber => "amber",
            Self::Coral => "coral",
            Self::Purple => "purple",
            Self::Graphite => "graphite",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Blue => "Mavi",
            Self::Emerald => "Zümrüt",
            Self::Amber => "Kehribar",
            Self::Coral => "Mercan",
            Self::Purple => "Mor",
            Self::Graphite => "Grafit",
        }
    }

    pub fn fill_hex(self) -> u32 {
        match self {
            Self::Blue => 0x2D81FF,
            Self::Emerald => 0x10B981,
            Self::Amber => 0xD97706,
            Self::Coral => 0xE11D48,
            Self::Purple => 0x8B5CF6,
            Self::Graphite => 0x52525B,
        }
    }

    pub fn dark_text_hex(self) -> u32 {
        match self {
            Self::Blue => 0x74AAFF,
            Self::Emerald => 0x3FD6B8,
            Self::Amber => 0xFFC14D,
            Self::Coral => 0xFF6B8A,
            Self::Purple => 0xB494FF,
            Self::Graphite => 0xC4C4CC,
        }
    }

    pub fn light_text_hex(self) -> u32 {
        match self {
            Self::Blue => 0x1659C4,
            Self::Emerald => 0x0A7563,
            Self::Amber => 0x8A5800,
            Self::Coral => 0xB31D3F,
            Self::Purple => 0x5B32B4,
            Self::Graphite => 0x2E2E36,
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        let normalized = key.trim().to_ascii_lowercase();
        Self::ALL
            .iter()
            .copied()
            .find(|preset| preset.key() == normalized)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToolMonogramColors {
    pub bg: Hsla,
    pub border: Hsla,
    pub text: Hsla,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub surface_canvas: Hsla,
    pub surface_card: Hsla,
    pub surface_inset: Hsla,
    pub surface_popover: Hsla,
    pub surface_log_inner: Hsla,
    pub surface_hover: Hsla,
    pub border_subtle: Hsla,
    pub border_popover: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub btn_primary_bg: Hsla,
    pub btn_primary_fg: Hsla,
    pub status_success: Hsla,
    pub status_warning: Hsla,
    pub status_error: Hsla,
    pub status_info: Hsla,
    pub accent_fill: Hsla,
    pub accent_text: Hsla,
    pub accent_fill_hex: u32,
    pub accent_label: &'static str,
}

impl ThemePalette {
    pub fn resolve(preference: ThemePreference, accent_spec: &str, system_dark: bool) -> Self {
        let is_dark = match preference {
            ThemePreference::System => system_dark,
            ThemePreference::Dark => true,
            ThemePreference::Light => false,
        };

        let (accent_fill_hex, accent_text_hex, accent_label) =
            resolve_accent_hexes(accent_spec, is_dark);

        if is_dark {
            Self {
                is_dark: true,
                surface_canvas: rgb(0x0B0C10).into(),
                surface_card: rgb(0x13151B).into(),
                surface_inset: rgb(0x191C24).into(),
                surface_popover: rgb(0x1C202B).into(),
                surface_log_inner: rgb(0x08090C).into(),
                surface_hover: rgb(0x1E222C).into(),
                border_subtle: rgb(0x252834).into(),
                border_popover: rgb(0x3A4154).into(),
                text_primary: rgb(0xF2F1EE).into(),
                text_secondary: rgb(0x989CA8).into(),
                btn_primary_bg: rgb(0xF2F1EE).into(),
                btn_primary_fg: rgb(0x0B0C10).into(),
                status_success: rgb(0x3FD6B8).into(),
                status_warning: rgb(0xFFC14D).into(),
                status_error: rgb(0xFF6259).into(),
                status_info: rgb(0x58B4D1).into(),
                accent_fill: rgb(accent_fill_hex).into(),
                accent_text: rgb(accent_text_hex).into(),
                accent_fill_hex,
                accent_label,
            }
        } else {
            Self {
                is_dark: false,
                surface_canvas: rgb(0xEEEDE9).into(),
                surface_card: rgb(0xFFFFFF).into(),
                surface_inset: rgb(0xE7E5DF).into(),
                surface_popover: rgb(0xFFFFFF).into(),
                surface_log_inner: rgb(0xE7E5DF).into(),
                surface_hover: rgb(0xF5F4F0).into(),
                border_subtle: rgb(0xD6D4CE).into(),
                border_popover: rgb(0xC7C4BC).into(),
                text_primary: rgb(0x101014).into(),
                text_secondary: rgb(0x55555F).into(),
                btn_primary_bg: rgb(0x101014).into(),
                btn_primary_fg: rgb(0xF2F1EE).into(),
                status_success: rgb(0x0A7563).into(),
                status_warning: rgb(0x8A5800).into(),
                status_error: rgb(0xB3261E).into(),
                status_info: rgb(0x0F6B8A).into(),
                accent_fill: rgb(accent_fill_hex).into(),
                accent_text: rgb(accent_text_hex).into(),
                accent_fill_hex,
                accent_label,
            }
        }
    }

    pub fn monogram_colors(&self, kind: ToolKind) -> ToolMonogramColors {
        let (bg, border, text) = if self.is_dark {
            match kind {
                ToolKind::CargoBin => (0x152238, 0x284775, 0x74AAFF),
                ToolKind::KnowledgeRepo => (0x0F2B26, 0x1E5E52, 0x3FD6B8),
                ToolKind::ScriptTool => (0x2D2010, 0x6A4816, 0xFFC14D),
                ToolKind::CustomCommand => (0x221938, 0x4E3680, 0xB494FF),
            }
        } else {
            match kind {
                ToolKind::CargoBin => (0xE6EFFD, 0xB8CEF5, 0x1659C4),
                ToolKind::KnowledgeRepo => (0xE2F4F0, 0xA8DDD2, 0x0A7563),
                ToolKind::ScriptTool => (0xFBF0DC, 0xE6C78F, 0x8A5800),
                ToolKind::CustomCommand => (0xF0EBFD, 0xC8B7F5, 0x5B32B4),
            }
        };
        ToolMonogramColors {
            bg: rgb(bg).into(),
            border: rgb(border).into(),
            text: rgb(text).into(),
        }
    }
}

pub fn parse_hex_color(input: &str) -> Option<u32> {
    let trimmed = input.trim();
    let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}

pub fn format_hex_color(color: u32) -> String {
    format!("#{:06X}", color & 0xFF_FFFF)
}

fn resolve_accent_hexes(spec: &str, is_dark: bool) -> (u32, u32, &'static str) {
    if let Some(preset) = AccentPreset::from_key(spec) {
        let text = if is_dark {
            preset.dark_text_hex()
        } else {
            preset.light_text_hex()
        };
        return (preset.fill_hex(), text, preset.label());
    }

    if let Some(custom) = parse_hex_color(spec) {
        let card_surface = if is_dark { 0x13151B } else { 0xFFFFFF };
        let text = ensure_accessible_text(custom, card_surface, is_dark);
        return (custom, text, "Özel");
    }

    let fallback = AccentPreset::Blue;
    let text = if is_dark {
        fallback.dark_text_hex()
    } else {
        fallback.light_text_hex()
    };
    (fallback.fill_hex(), text, fallback.label())
}

fn ensure_accessible_text(color: u32, bg: u32, is_dark: bool) -> u32 {
    if contrast_ratio(color, bg) >= 4.5 {
        return color;
    }
    if is_dark {
        mix_rgb(color, 0xFFFFFF, 0.45)
    } else {
        mix_rgb(color, 0x000000, 0.40)
    }
}

fn mix_rgb(a: u32, b: u32, t: f32) -> u32 {
    let ar = ((a >> 16) & 0xFF) as f32;
    let ag = ((a >> 8) & 0xFF) as f32;
    let ab = (a & 0xFF) as f32;
    let br = ((b >> 16) & 0xFF) as f32;
    let bg = ((b >> 8) & 0xFF) as f32;
    let bb = (b & 0xFF) as f32;
    let r = (ar + (br - ar) * t).round().clamp(0.0, 255.0) as u32;
    let g = (ag + (bg - ag) * t).round().clamp(0.0, 255.0) as u32;
    let bl = (ab + (bb - ab) * t).round().clamp(0.0, 255.0) as u32;
    (r << 16) | (g << 8) | bl
}

pub fn relative_luminance(hex: u32) -> f32 {
    let channel = |shift: u32| {
        let srgb = ((hex >> shift) & 0xFF) as f32 / 255.0;
        if srgb <= 0.03928 {
            srgb / 12.92
        } else {
            ((srgb + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
}

pub fn contrast_ratio(fg_hex: u32, bg_hex: u32) -> f32 {
    let l1 = relative_luminance(fg_hex);
    let l2 = relative_luminance(bg_hex);
    let (bright, dark) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (bright + 0.05) / (dark + 0.05)
}

pub fn apply_to_gpui_theme(palette: &ThemePalette, cx: &mut App) {
    let mode = if palette.is_dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    Theme::change(mode, None, cx);
    Theme::update(cx, |theme| {
        let target = if palette.is_dark {
            Rc::make_mut(&mut theme.dark_theme)
        } else {
            Rc::make_mut(&mut theme.light_theme)
        };
        let bg = Some(format_hex_color(if palette.is_dark { 0x0B0C10 } else { 0xEEEDE9 }).into());
        let fg = Some(format_hex_color(if palette.is_dark { 0xF2F1EE } else { 0x101014 }).into());
        let muted =
            Some(format_hex_color(if palette.is_dark { 0x191C24 } else { 0xE7E5DF }).into());
        let muted_fg =
            Some(format_hex_color(if palette.is_dark { 0x989CA8 } else { 0x55555F }).into());
        let border =
            Some(format_hex_color(if palette.is_dark { 0x252834 } else { 0xD6D4CE }).into());
        let primary =
            Some(format_hex_color(if palette.is_dark { 0xF2F1EE } else { 0x101014 }).into());
        let primary_fg =
            Some(format_hex_color(if palette.is_dark { 0x0B0C10 } else { 0xF2F1EE }).into());
        let accent = Some(format_hex_color(palette.accent_fill_hex).into());
        target.colors.background = bg.clone();
        target.colors.foreground = fg.clone();
        target.colors.popover =
            Some(format_hex_color(if palette.is_dark { 0x1C202B } else { 0xFFFFFF }).into());
        target.colors.popover_foreground = fg.clone();
        target.colors.muted = muted;
        target.colors.muted_foreground = muted_fg;
        target.colors.border = border;
        target.colors.primary = primary;
        target.colors.primary_foreground = primary_fg;
        target.colors.accent = accent;
        target.colors.accent_foreground = Some("#FFFFFF".into());

        theme.colors.background = palette.surface_canvas;
        theme.colors.foreground = palette.text_primary;
        theme.colors.popover = palette.surface_popover;
        theme.colors.popover_foreground = palette.text_primary;
        theme.colors.muted = palette.surface_inset;
        theme.colors.muted_foreground = palette.text_secondary;
        theme.colors.border = palette.border_subtle;
        theme.colors.primary = palette.btn_primary_bg;
        theme.colors.primary_foreground = palette.btn_primary_fg;
        theme.colors.accent = palette.accent_fill;
        theme.colors.accent_foreground = rgb(0xFFFFFF).into();
    });
}

#[cfg(test)]
mod tests {
    use super::{AccentPreset, contrast_ratio, format_hex_color, parse_hex_color};

    #[test]
    fn all_accent_presets_meet_wcag_aa_contrast_on_both_card_surfaces() {
        let dark_card = 0x13151B;
        let light_card = 0xFFFFFF;

        for preset in AccentPreset::ALL {
            let dark_ratio = contrast_ratio(preset.dark_text_hex(), dark_card);
            assert!(
                dark_ratio >= 4.5,
                "{} dark text contrast too low: {dark_ratio:.2}",
                preset.label()
            );

            let light_ratio = contrast_ratio(preset.light_text_hex(), light_card);
            assert!(
                light_ratio >= 4.5,
                "{} light text contrast too low: {light_ratio:.2}",
                preset.label()
            );
        }
    }

    #[test]
    fn parses_and_formats_custom_hex_colors() {
        assert_eq!(parse_hex_color("#2d81ff"), Some(0x2D81FF));
        assert_eq!(parse_hex_color("10B981"), Some(0x10B981));
        assert_eq!(parse_hex_color("not-hex"), None);
        assert_eq!(parse_hex_color("#FFF"), None);
        assert_eq!(format_hex_color(0x2D81FF), "#2D81FF");
    }

    #[test]
    fn custom_command_monogram_meets_wcag_aa_contrast() {
        assert!(contrast_ratio(0xB494FF, 0x221938) >= 4.5);
        assert!(contrast_ratio(0x5B32B4, 0xF0EBFD) >= 4.5);
    }

    #[test]
    fn status_info_meets_wcag_aa_contrast_on_both_card_surfaces() {
        assert!(contrast_ratio(0x58B4D1, 0x13151B) >= 4.5);
        assert!(contrast_ratio(0x0F6B8A, 0xFFFFFF) >= 4.5);
    }
}
