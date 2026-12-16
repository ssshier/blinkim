//! **BlinkIM — Floating Mist Glass** theme system & color palettes.

use cpui::{Color, Gradient, Theme};

/// 6 套主题配色预设（雾蓝 / 黛青 / 暮紫 / 松石 / 琥珀 / 石墨）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DshAccent {
    Mist,
    Daiqing,
    Dusk,
    Turquoise,
    Amber,
    Graphite,
}

impl DshAccent {
    pub const ALL: [DshAccent; 6] = [
        DshAccent::Mist,
        DshAccent::Daiqing,
        DshAccent::Dusk,
        DshAccent::Turquoise,
        DshAccent::Amber,
        DshAccent::Graphite,
    ];

    pub fn i18n_key(self) -> &'static str {
        match self {
            DshAccent::Mist => "accent-mist",
            DshAccent::Daiqing => "accent-daiqing",
            DshAccent::Dusk => "accent-dusk",
            DshAccent::Turquoise => "accent-turquoise",
            DshAccent::Amber => "accent-amber",
            DshAccent::Graphite => "accent-graphite",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            DshAccent::Mist => "mist",
            DshAccent::Daiqing => "daiqing",
            DshAccent::Dusk => "dusk",
            DshAccent::Turquoise => "turquoise",
            DshAccent::Amber => "amber",
            DshAccent::Graphite => "graphite",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "mist" => Some(DshAccent::Mist),
            "daiqing" => Some(DshAccent::Daiqing),
            "dusk" => Some(DshAccent::Dusk),
            "turquoise" => Some(DshAccent::Turquoise),
            "amber" => Some(DshAccent::Amber),
            "graphite" => Some(DshAccent::Graphite),
            _ => None,
        }
    }

    pub fn swatch_color(self, dark: bool) -> Color {
        let hex = match (self, dark) {
            (DshAccent::Mist, false) => 0x4B67B4,
            (DshAccent::Mist, true) => 0x97B1F0,
            (DshAccent::Daiqing, false) => 0x236185,
            (DshAccent::Daiqing, true) => 0x8CB9D7,
            (DshAccent::Dusk, false) => 0x726291,
            (DshAccent::Dusk, true) => 0xB8ABD2,
            (DshAccent::Turquoise, false) => 0x34766F,
            (DshAccent::Turquoise, true) => 0x8DBEB7,
            (DshAccent::Amber, false) => 0x8D6636,
            (DshAccent::Amber, true) => 0xCCAC87,
            (DshAccent::Graphite, false) => 0x2C2E32,
            (DshAccent::Graphite, true) => 0xE5E8ED,
        };
        Color::hex(hex)
    }
}

/// **Mist Glass & Night Slate** 主题色板（70% 中性面 + 25% 文字细线 + ≤5% 强调色）。
#[derive(Clone, Copy)]
pub(crate) struct DshPalette {
    pub bg_top: Color,
    pub bg_bottom: Color,
    pub background: Color,
    pub glass_top: Color,
    pub glass_bottom: Color,
    pub glass_border: Color,
    pub glass_shadow: Color,
    pub surface: Color,
    pub surface_low: Color,
    pub surface_container: Color,
    pub surface_high: Color,
    pub surface_highest: Color,
    pub primary: Color,
    pub on_primary: Color,
    pub primary_container: Color,
    pub user_bubble_bg: Color,
    pub user_bubble_bot: Color,
    pub user_bubble_fg: Color,
    pub user_bubble_meta: Color,
    pub accent_blue: Color,
    pub on_surface: Color,
    pub on_surface_variant: Color,
    pub outline_variant: Color,
    pub success: Color,
    pub warning: Color,
    pub purple: Color,
    pub error: Color,
}

impl DshPalette {
    pub fn backdrop_gradient(&self) -> Gradient {
        Gradient::linear(160.0, self.bg_top, self.bg_bottom)
    }

    pub fn glass_gradient(&self) -> Gradient {
        Gradient::linear(180.0, self.glass_top, self.glass_bottom)
    }

    pub fn bubble_gradient(&self) -> Gradient {
        Gradient::linear(155.0, self.user_bubble_bg, self.user_bubble_bot)
    }

    pub fn for_mode(dark: bool, accent: DshAccent) -> Self {
        let (
            seed_l,
            container_l,
            on_container_l,
            bubble_l,
            seed_d,
            on_seed_d,
            container_d,
            on_container_d,
            bubble_d,
        ) = match accent {
            DshAccent::Mist => (
                0x4B67B4, 0xDEE8FF, 0x213262, 0xD9E4FD, 0x97B1F0, 0x121C34, 0x2E3C5F, 0xD8E1F6,
                0x293144,
            ),
            DshAccent::Daiqing => (
                0x236185, 0xDBEAF5, 0x123950, 0xD6E7F3, 0x8CB9D7, 0x0D1F2B, 0x274152, 0xD5E3ED,
                0x26333C,
            ),
            DshAccent::Dusk => (
                0x726291, 0xEAE5F4, 0x392F4C, 0xE6E1F1, 0xB8ABD2, 0x1F1A29, 0x40394F, 0xE2DEEC,
                0x332F3B,
            ),
            DshAccent::Turquoise => (
                0x34766F, 0xDBECE9, 0x123D39, 0xD6E8E6, 0x8DBEB7, 0x0D211F, 0x274340, 0xD6E5E2,
                0x263533,
            ),
            DshAccent::Amber => (
                0x8D6636, 0xF2E6D9, 0x483011, 0xEEE2D3, 0xCCAC87, 0x271A0C, 0x4C3A25, 0xEADFD3,
                0x392F24,
            ),
            DshAccent::Graphite => (
                0x2C2E32, 0xE3E6EC, 0x2C2E32, 0xE0E3E8, 0xE5E8ED, 0x191B1E, 0x3B3D41, 0xDEE1E7,
                0x2E3034,
            ),
        };

        let (bg_top_l, bg_bot_l, bg_top_d, bg_bot_d) = match accent {
            DshAccent::Mist => (0xE7EFFD, 0xF5F4FB, 0x1D2332, 0x181A22),
            DshAccent::Daiqing => (0xE5F1F8, 0xF3F6FA, 0x1A242E, 0x171B21),
            DshAccent::Dusk => (0xEFEBF8, 0xF8F4F7, 0x221F2D, 0x1A1820),
            DshAccent::Turquoise => (0xE5F2F0, 0xF3F7F7, 0x192524, 0x171C1C),
            DshAccent::Amber => (0xF6EFE7, 0xFAF7F4, 0x26211B, 0x1C1916),
            DshAccent::Graphite => (0xECEEF2, 0xF6F7F9, 0x1E2024, 0x18191C),
        };

        if dark {
            Self {
                bg_top: Color::hex(bg_top_d),
                bg_bottom: Color::hex(bg_bot_d),
                background: Color::hex(0x1C1F28),
                glass_top: Color::hex(0x262B36),
                glass_bottom: Color::hex(0x1F232D),
                glass_border: Color::hex(0x383F4F),
                glass_shadow: Color::hex(0x03060D).alpha(0.28),
                surface: Color::hex(0x232732),
                surface_low: Color::hex(0x292E3B),
                surface_container: Color::hex(0x2E3442),
                surface_high: Color::hex(0x343B4B),
                surface_highest: Color::hex(0x3A4152),
                primary: Color::hex(seed_d),
                on_primary: Color::hex(on_seed_d),
                primary_container: Color::hex(container_d),
                user_bubble_bg: Color::hex(bubble_d),
                user_bubble_bot: Color::hex(container_d),
                user_bubble_fg: Color::hex(on_container_d),
                user_bubble_meta: Color::hex(0x9A9EA9),
                accent_blue: Color::hex(seed_d),
                on_surface: Color::hex(0xE6E9F0),
                on_surface_variant: Color::hex(0xB6BBC5),
                outline_variant: Color::hex(0xFFFFFF).alpha(0.07),
                success: Color::hex(0x6BCB95),
                warning: Color::hex(0xFFBF69),
                purple: Color::hex(0xBEAEDE),
                error: Color::hex(0xE69089),
            }
        } else {
            // Keep a faint accent tint behind the borderless light panels.
            let background = Color::hex(0xF7F8FB);
            Self {
                bg_top: Color::hex(bg_top_l).mix(background, 0.72),
                bg_bottom: Color::hex(bg_bot_l).mix(background, 0.72),
                background,
                glass_top: Color::hex(0xFFFFFF),
                glass_bottom: Color::hex(0xFCFDFE),
                glass_border: Color::hex(0x000000).alpha(0.0),
                glass_shadow: Color::hex(0x0B152D).alpha(0.035),
                surface: Color::hex(0xF9FBFF),
                surface_low: Color::hex(0xF4F7FC),
                surface_container: Color::hex(0xEDF1F9),
                surface_high: Color::hex(0xFFFFFF),
                surface_highest: Color::hex(0xDFE4EE),
                primary: Color::hex(seed_l),
                on_primary: Color::hex(0xFFFFFF),
                primary_container: Color::hex(container_l),
                user_bubble_bg: Color::hex(bubble_l),
                user_bubble_bot: Color::hex(container_l),
                user_bubble_fg: Color::hex(on_container_l),
                user_bubble_meta: Color::hex(0x646974),
                accent_blue: Color::hex(seed_l),
                on_surface: Color::hex(0x1E232E),
                on_surface_variant: Color::hex(0x4F5562),
                outline_variant: Color::hex(0x1E232E).alpha(0.07),
                success: Color::hex(0x1F7A4C),
                warning: Color::hex(0x995300),
                purple: Color::hex(0x6B578F),
                error: Color::hex(0xA54743),
            }
        }
    }
}

pub(crate) fn dsh_theme(dark: bool, accent: DshAccent) -> Theme {
    let p = DshPalette::for_mode(dark, accent);
    let mut t = if dark { Theme::dark() } else { Theme::light() };
    t.background = p.background;
    t.foreground = p.on_surface;
    t.surface = p.surface;
    t.muted = p.surface_container;
    t.muted_foreground = p.on_surface_variant;
    t.border = p.outline_variant;
    t.border_strong = if dark {
        Color::hex(0xFFFFFF).alpha(0.14)
    } else {
        Color::hex(0x1E232E).alpha(0.12)
    };
    t.shadow = p.glass_shadow;
    t.accent = p.primary;
    t.accent_hover = p.primary;
    t.accent_active = p.primary;
    t.accent_foreground = p.on_primary;
    t.secondary = p.surface_container;
    t.secondary_foreground = p.on_surface;
    t.success = p.success;
    t.warning = p.warning;
    t.danger = p.error;
    t.ring = p.primary;
    t.radius_sm = 6.0;
    t.radius = 12.0;
    t.radius_lg = 16.0;
    t
}
