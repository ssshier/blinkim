//! **BlinkIM — Floating Mist Glass** theme system & color palettes.

use cpui::{Color, CursorIcon, Gradient, Theme, Ui};

/// 界面字号缩放档位（紧凑 / 标准 / 舒适），对应 `cpui::Theme::with_text_scale`。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FontScale {
    Compact,
    #[default]
    Standard,
    Comfortable,
}

impl FontScale {
    pub const ALL: [FontScale; 3] = [
        FontScale::Compact,
        FontScale::Standard,
        FontScale::Comfortable,
    ];

    pub fn id(self) -> &'static str {
        match self {
            FontScale::Compact => "compact",
            FontScale::Standard => "standard",
            FontScale::Comfortable => "comfortable",
        }
    }

    pub fn from_id(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "compact" => Some(FontScale::Compact),
            "standard" => Some(FontScale::Standard),
            "comfortable" => Some(FontScale::Comfortable),
            _ => None,
        }
    }

    pub fn i18n_key(self) -> &'static str {
        match self {
            FontScale::Compact => "settings-text-scale-compact",
            FontScale::Standard => "settings-text-scale-standard",
            FontScale::Comfortable => "settings-text-scale-comfortable",
        }
    }

    pub fn factor(self) -> f32 {
        match self {
            FontScale::Compact => 0.92,
            FontScale::Standard => 1.0,
            FontScale::Comfortable => 1.12,
        }
    }
}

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
    pub user_bubble_fg: Color,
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

    /// Unified soft tint fill for selected rows, icon badges, and active nav pills (60-30-10).
    pub fn tint_soft(&self, is_dark: bool) -> Color {
        self.primary.alpha(if is_dark { 0.18 } else { 0.10 })
    }

    /// Unified soft hairline border for selected cards and focused controls.
    pub fn tint_border(&self, is_dark: bool) -> Color {
        self.primary.alpha(if is_dark { 0.44 } else { 0.34 })
    }

    /// Unified neutral track fill for segmented controls, tonal pills, and secondary buttons.
    pub fn control_track(&self, is_dark: bool) -> Color {
        if is_dark {
            self.surface_container.alpha(0.72)
        } else {
            Color::hex(0x1E232E).alpha(0.055)
        }
    }

    /// Soft tinted background for semantic status badges and icon circles.
    pub fn badge_bg(&self, color: Color, is_dark: bool) -> Color {
        color.alpha(if is_dark { 0.18 } else { 0.11 })
    }

    /// Subtle hairline border visible in both light and dark modes.
    pub fn subtle_border(&self, is_dark: bool) -> Color {
        if is_dark {
            self.glass_border
        } else {
            self.outline_variant
        }
    }

    /// Control outline for unselected circular check indicators and handles.
    pub fn outline(&self, is_dark: bool) -> Color {
        if is_dark {
            Color::hex(0xFFFFFF).alpha(0.16)
        } else {
            Color::hex(0x1E232E).alpha(0.16)
        }
    }

    /// High-contrast foreground on `error` destructive pills.
    pub fn on_error(&self, is_dark: bool) -> Color {
        if is_dark {
            Color::hex(0x3E1211)
        } else {
            Color::hex(0xFFFFFF)
        }
    }

    pub fn is_dark(&self) -> bool {
        self.background.r < 0.5
    }

    pub fn for_mode(dark: bool, accent: DshAccent) -> Self {
    let (
        seed_l,
        on_container_l,
        seed_d,
        on_seed_d,
        on_container_d,
    ) = match accent {
        DshAccent::Mist => (0x4B67B4, 0x213262, 0x97B1F0, 0x121C34, 0xD8E1F6),
        DshAccent::Daiqing => (0x236185, 0x123950, 0x8CB9D7, 0x0D1F2B, 0xD5E3ED),
        DshAccent::Dusk => (0x726291, 0x392F4C, 0xB8ABD2, 0x1F1A29, 0xE2DEEC),
        DshAccent::Turquoise => (0x34766F, 0x123D39, 0x8DBEB7, 0x0D211F, 0xD6E5E2),
        DshAccent::Amber => (0x8D6636, 0x483011, 0xCCAC87, 0x271A0C, 0xEADFD3),
        DshAccent::Graphite => (0x2C2E32, 0x2C2E32, 0xE5E8ED, 0x191B1E, 0xDEE1E7),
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
                user_bubble_fg: Color::hex(on_container_d),
                on_surface: Color::hex(0xE6E9F0),
                on_surface_variant: Color::hex(0xB6BBC5),
                outline_variant: Color::hex(0xFFFFFF).alpha(0.07),
                success: Color::hex(0x6BCB95),
                warning: Color::hex(0xFFBF69),
                purple: Color::hex(0xBEAEDE),
                error: Color::hex(0xE69089),
            }
        } else {
            // Crisp cool mist backdrop matching iOS/Android so white glass cards separate clearly.
            let background = Color::hex(0xEBF1F8);
            Self {
                bg_top: Color::hex(bg_top_l).mix(background, 0.36),
                bg_bottom: Color::hex(bg_bot_l).mix(background, 0.44),
                background,
                glass_top: Color::hex(0xFFFFFF).alpha(0.96),
                glass_bottom: Color::hex(0xF8FBFF).alpha(0.92),
                glass_border: Color::hex(0x1E232E).alpha(0.065),
                glass_shadow: Color::hex(0x0B152D).alpha(0.055),
                surface: Color::hex(0xF7FAFE),
                surface_low: Color::hex(0xF2F6FB),
                surface_container: Color::hex(0xE9EFF7),
                surface_high: Color::hex(0xFFFFFF),
                surface_highest: Color::hex(0xDCE3EE),
                primary: Color::hex(seed_l),
                on_primary: Color::hex(0xFFFFFF),
                user_bubble_fg: Color::hex(on_container_l),
                on_surface: Color::hex(0x1E232E),
                on_surface_variant: Color::hex(0x4F5562),
                outline_variant: Color::hex(0x1E232E).alpha(0.08),
                success: Color::hex(0x1F7A4C),
                warning: Color::hex(0x995300),
                purple: Color::hex(0x6B578F),
                error: Color::hex(0xA54743),
            }
        }
    }
}

#[cfg(test)]
pub(crate) fn dsh_theme(dark: bool, accent: DshAccent) -> Theme {
    dsh_theme_scaled(dark, accent, FontScale::Standard)
}

pub(crate) fn dsh_theme_scaled(dark: bool, accent: DshAccent, scale: FontScale) -> Theme {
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
    t.secondary = p.control_track(dark);
    t.secondary_foreground = p.on_surface;
    t.success = p.success;
    t.warning = p.warning;
    t.danger = p.error;
    t.ring = p.primary;
    t.radius_sm = 8.0;
    t.radius = 12.0;
    t.radius_lg = 18.0;
    t.switch_thumb_off = if dark {
        Color::hex(0xE6E9F0)
    } else {
        Color::hex(0xFFFFFF)
    };
    if (scale.factor() - 1.0).abs() > f32::EPSILON {
        t = t.with_text_scale(scale.factor());
    }
    t
}

/// Unified desktop typography scale (mirrors iOS/Android Mist Glass hierarchy).
#[allow(dead_code)]
pub(crate) mod typo {
    pub const TITLE: f32 = 18.0;
    pub const HEADING: f32 = 15.0;
    pub const BODY: f32 = 14.0;
    pub const BODY_LH: f32 = 21.0;
    pub const UI: f32 = 13.0;
    pub const META: f32 = 12.0;
    pub const META_LH: f32 = 17.5;
    pub const CAPTION: f32 = 11.0;
    pub const BADGE: f32 = 10.5;
}

/// Circular selection indicator matching iOS `BlinkCheckCircle` and Android `SelectionCheckIndicator`.
pub(crate) fn check_circle(ui: &mut Ui<'_>, checked: bool, pal: DshPalette) {
    let dark = pal.is_dark();
    if checked {
        ui.row()
            .w(20)
            .h(20)
            .rounded_full()
            .bg(pal.primary)
            .items_center()
            .justify_center()
            .children(|ui| {
                crate::icons::draw(ui, crate::icons::BlinkIcon::Check, 12.0, pal.on_primary);
            });
    } else {
        ui.row()
            .w(20)
            .h(20)
            .rounded_full()
            .bg(pal.surface.alpha(0.0))
            .border(1.5, pal.outline(dark))
            .children(|_| {});
    }
}

/// Soft neutral capsule pill button (`control_track` + subtle hairline) matching iOS `BlinkTonalButtonStyle`.
pub(crate) fn tonal_pill_button(
    ui: &mut Ui<'_>,
    label: &str,
    icon: Option<crate::icons::BlinkIcon>,
    pal: DshPalette,
    tint: Option<Color>,
    full_width: bool,
) -> bool {
    let dark = pal.is_dark();
    let fg = tint.unwrap_or(pal.on_surface);
    let bg = pal.control_track(dark);
    let hover_bg = if dark {
        pal.surface_high.alpha(0.85)
    } else {
        Color::hex(0x1E232E).alpha(0.095)
    };
    let mut row = ui.row();
    if full_width {
        row = row.w_fill();
    }
    let (_, resp) = row
        .h(34)
        .px(14)
        .gap(6)
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(bg)
        .border(0.75, pal.subtle_border(dark))
        .hover(|s| s.bg(hover_bg))
        .children_with_response(|ui| {
            if let Some(ic) = icon {
                crate::icons::draw(ui, ic, 14.0, fg);
            }
            ui.text(label)
                .text_size(typo::META)
                .font_medium()
                .text_color(fg);
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}

/// Primary filled capsule pill button matching iOS `BlinkPrimaryButtonStyle`.
pub(crate) fn primary_pill_button(
    ui: &mut Ui<'_>,
    label: &str,
    icon: Option<crate::icons::BlinkIcon>,
    pal: DshPalette,
    enabled: bool,
    full_width: bool,
) -> bool {
    let dark = pal.is_dark();
    let fg = if enabled {
        pal.on_primary
    } else {
        pal.on_surface_variant.alpha(0.5)
    };
    let bg = if enabled {
        pal.primary
    } else {
        pal.control_track(dark)
    };
    let hover_bg = if enabled { pal.primary.alpha(0.88) } else { bg };
    let mut row = ui.row();
    if full_width {
        row = row.w_fill();
    }
    let (_, resp) = row
        .h(34)
        .px(16)
        .gap(6)
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(bg)
        .hover(|s| s.bg(hover_bg))
        .children_with_response(|ui| {
            if let Some(ic) = icon {
                crate::icons::draw(ui, ic, 14.0, fg);
            }
            ui.text(label)
                .text_size(typo::META)
                .font_medium()
                .text_color(fg);
        });
    if enabled && resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    enabled && resp.clicked()
}

/// Destructive filled capsule pill button matching iOS `BlinkDestructiveButtonStyle`.
pub(crate) fn destructive_pill_button(
    ui: &mut Ui<'_>,
    label: &str,
    icon: Option<crate::icons::BlinkIcon>,
    pal: DshPalette,
    full_width: bool,
) -> bool {
    let dark = pal.is_dark();
    let fg = pal.on_error(dark);
    let mut row = ui.row();
    if full_width {
        row = row.w_fill();
    }
    let (_, resp) = row
        .h(34)
        .px(16)
        .gap(6)
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(pal.error)
        .hover(|s| s.bg(pal.error.alpha(0.88)))
        .children_with_response(|ui| {
            if let Some(ic) = icon {
                crate::icons::draw(ui, ic, 14.0, fg);
            }
            ui.text(label)
                .text_size(typo::META)
                .font_medium()
                .text_color(fg);
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}

/// Single option pill inside a `control_track` segmented control bar.
pub(crate) fn segmented_option(
    ui: &mut Ui<'_>,
    label: &str,
    active: bool,
    pal: DshPalette,
) -> bool {
    let dark = pal.is_dark();
    let bg = if active {
        if dark {
            pal.surface_high
        } else {
            Color::hex(0xFFFFFF)
        }
    } else {
        pal.surface.alpha(0.0)
    };
    let fg = if active {
        pal.primary
    } else {
        pal.on_surface_variant
    };
    let border = if active {
        pal.subtle_border(dark)
    } else {
        pal.surface.alpha(0.0)
    };
    let (_, resp) = ui
        .row()
        .fill()
        .h(30)
        .px(10)
        .items_center()
        .justify_center()
        .rounded(9)
        .bg(bg)
        .border(0.5, border)
        .hover(|s| {
            s.bg(if active {
                bg
            } else {
                pal.surface_high.alpha(0.45)
            })
        })
        .children_with_response(|ui| {
            ui.text(label)
                .text_size(typo::META)
                .font_medium()
                .text_color(fg);
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}

/// Borderless semantic capsule status badge matching iOS `BlinkStatusPill`.
pub(crate) fn status_badge(ui: &mut Ui<'_>, label: &str, fg: Color, bg: Color) {
    ui.row()
        .px(9)
        .py(3)
        .rounded_full()
        .bg(bg)
        .items_center()
        .children(|ui| {
            ui.text(label)
                .text_size(typo::BADGE)
                .font_medium()
                .text_color(fg);
        });
}

/// Capsule toggle switch matching iOS/Android `Switch`.
pub(crate) fn toggle_switch(ui: &mut Ui<'_>, checked: bool, pal: DshPalette) -> bool {
    let dark = pal.is_dark();
    let track_bg = if checked {
        pal.primary
    } else {
        pal.control_track(dark)
    };
    let track_border = if checked {
        pal.primary
    } else {
        pal.subtle_border(dark)
    };
    let (_, resp) = ui
        .row()
        .w(42)
        .h(24)
        .p(2)
        .rounded_full()
        .bg(track_bg)
        .border(0.75, track_border)
        .items_center()
        .children_with_response(|ui| {
            if checked {
                ui.spacer();
            }
            ui.column()
                .w(18)
                .h(18)
                .rounded_full()
                .bg(Color::hex(0xFFFFFF))
                .shadow(4, 1, Color::hex(0x0B152D).alpha(if dark { 0.35 } else { 0.14 }))
                .children(|_| {});
            if !checked {
                ui.spacer();
            }
        });
    if resp.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    resp.clicked()
}
