#![allow(dead_code)]
//! Single source of truth for Design Tokens:
//! - 4px spacing scale (SP_1 .. SP_12)
//! - Concentric corner radius scale (`r_inner = R_outer - p`, aligned to 4px)
//! - 7-step typography hierarchy
//! - Light & Dark semantic color palettes (`Palette`)
//! - Persisted `ThemePref` (System | Light | Dark) synced with NSH & WeChat nav bar

use nsh_core::element::set_color_scheme;
use nsh_core::platform::Appearance;
use nsh_core::prelude::*;
use nsh_core::storage::Storage;

pub const STORAGE_THEME_KEY: &str = "__mp_theme_pref__";
const HOST_NAV_THEME_KEY: &str = "__nsh_nav_theme__";

// ---------- 4px Spacing Scale ----------

pub const SP_1: f32 = 4.0;
pub const SP_2: f32 = 8.0;
pub const SP_3: f32 = 12.0;
pub const SP_4: f32 = 16.0;
pub const SP_5: f32 = 20.0;
pub const SP_6: f32 = 24.0;
pub const SP_8: f32 = 32.0;
pub const SP_10: f32 = 40.0;
pub const SP_11: f32 = 44.0;
pub const SP_12: f32 = 48.0;

/// Page horizontal gutter (16px).
pub const PAGE_X: f32 = SP_4;
/// Bottom padding so scrollable content clears the floating Liquid Glass Dock (26 * 4px).
pub const DOCK_CLEARANCE: f32 = 104.0;

// ---------- Concentric Corner Radii (4px grid, r_inner = R_outer - p) ----------

pub const RAD_XS: f32 = 4.0;
pub const RAD_SM: f32 = 8.0;
pub const RAD_MD: f32 = 12.0;
pub const RAD_LG: f32 = 16.0;
pub const RAD_XL: f32 = 20.0;
pub const RAD_2XL: f32 = 24.0;
pub const RAD_3XL: f32 = 28.0;
pub const RAD_PILL: f32 = 999.0;

/// Computes concentric inner radius `max(4, R_outer - padding)` snapped to the 4px grid.
/// Keeps pill containers (`>= 900`) as pills.
pub const fn inner_radius(outer: f32, padding: f32) -> f32 {
    if outer >= 900.0 {
        return RAD_PILL;
    }
    let raw = outer - padding;
    if raw <= RAD_XS {
        return RAD_XS;
    }
    // Snap down to nearest 4px step so inner curvature never looks flatter than outer.
    let steps = (raw / 4.0) as i32;
    let snapped = (steps as f32) * 4.0;
    if snapped < RAD_XS {
        RAD_XS
    } else {
        snapped
    }
}

// ---------- Motion Tokens (Tip 011 Easing Curves + Tip 027 Elastic Entrances) ----------

pub const DUR_FAST: f32 = 140.0;
pub const DUR_TAB: f32 = 190.0;
pub const DUR_MD: f32 = 240.0;
pub const DUR_DIALOG: f32 = 280.0;

pub const EASE_OUT_STRONG: [f32; 4] = [0.22, 1.0, 0.36, 1.0];
pub const EASE_OUT_ELASTIC: [f32; 4] = [0.2, 1.32, 0.35, 1.0];
pub const EASE_OUT_SOFT: [f32; 4] = [0.0, 0.0, 0.58, 1.0];
pub const EASE_IN_OUT: [f32; 4] = [0.42, 0.0, 0.58, 1.0];

// ---------- Typography Scale (7 clean steps) ----------

pub const TEXT_XS: f32 = 11.0;
pub const TEXT_SM: f32 = 12.0;
pub const TEXT_MD: f32 = 13.0;
pub const TEXT_BASE: f32 = 14.0;
pub const TEXT_LG: f32 = 16.0;
pub const TEXT_XL: f32 = 20.0;
pub const TEXT_2XL: f32 = 24.0;

// ---------- Theme Preference ----------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemePref {
    System,
    Light,
    Dark,
}

impl ThemePref {
    pub fn as_str(self) -> &'static str {
        match self {
            ThemePref::System => "system",
            ThemePref::Light => "light",
            ThemePref::Dark => "dark",
        }
    }

    pub fn from_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "light" => ThemePref::Light,
            "dark" => ThemePref::Dark,
            _ => ThemePref::System,
        }
    }

    pub fn to_appearance(self) -> Appearance {
        match self {
            ThemePref::System => Appearance::System,
            ThemePref::Light => Appearance::Light,
            ThemePref::Dark => Appearance::Dark,
        }
    }
}

pub fn load_theme_pref() -> ThemePref {
    Storage::get_item(STORAGE_THEME_KEY)
        .map(|v| ThemePref::from_str(&v))
        .unwrap_or(ThemePref::System)
}

pub fn resolve_dark(pref: ThemePref) -> bool {
    match pref {
        ThemePref::System => dark(),
        ThemePref::Light => false,
        ThemePref::Dark => true,
    }
}

pub fn apply_theme_pref(pref: ThemePref, persist: bool) {
    if persist {
        let _ = Storage::set_item(STORAGE_THEME_KEY, pref.as_str());
    }
    set_color_scheme(pref.to_appearance());
    let is_dark = resolve_dark(pref);
    let _ = Storage::set_item(HOST_NAV_THEME_KEY, if is_dark { "dark" } else { "light" });
}

// ---------- Semantic Color Palette ----------

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub is_dark: bool,

    // Backdrop gradient & ambient liquid-glass blobs
    pub bg_top: u32,
    pub bg_mid: u32,
    pub bg_bot: u32,
    pub blob_primary: u32,
    pub blob_secondary: u32,

    // Surfaces (rgba hex 0xRRGGBBAA)
    pub surface: u32,
    pub surface_elevated: u32,
    pub surface_subtle: u32,
    pub surface_muted: u32,
    pub surface_glass: u32,
    pub surface_glass_strong: u32,
    pub surface_glass_tint: u32,
    pub dock_bg: u32,
    pub dock_border: u32,

    // Borders
    pub border: u32,
    pub border_subtle: u32,
    pub border_strong: u32,
    pub border_glass: u32,
    pub divider: u32,

    // Text (rgb hex 0xRRGGBB)
    pub text_primary: u32,
    pub text_secondary: u32,
    pub text_muted: u32,
    pub text_on_accent: u32,

    // Brand / Accent (Emerald)
    pub accent: u32,
    pub accent_strong: u32,
    pub accent_text: u32,
    pub accent_grad_from: u32,
    pub accent_grad_to: u32,
    pub accent_soft: u32,
    pub accent_soft_strong: u32,
    pub accent_border: u32,

    // Semantic Statuses
    pub info_text: u32,
    pub info_soft: u32,
    pub info_border: u32,

    pub success_text: u32,
    pub success_soft: u32,
    pub success_border: u32,

    pub warning_text: u32,
    pub warning_soft: u32,
    pub warning_border: u32,

    pub danger_text: u32,
    pub danger_soft: u32,
    pub danger_border: u32,

    // Media, Skeletons & Overlays
    pub poster_bg: u32,
    pub skeleton_bg: u32,
    pub skeleton_hi: u32,
    pub scrim_soft: u32,
    pub scrim_strong: u32,
    pub rating_bg: u32,
    pub rating_text: u32,
    pub toast_bg: u32,
    pub toast_border: u32,
    pub toast_text: u32,
}

pub const LIGHT_PALETTE: Palette = Palette {
    is_dark: false,

    bg_top: 0xeaf1f8,
    bg_mid: 0xf4f7fa,
    bg_bot: 0xe8f3ef,
    blob_primary: 0x34d39926,
    blob_secondary: 0x60a5fa1c,

    surface: 0xffffffeb,
    surface_elevated: 0xffffffff,
    surface_subtle: 0xf1f5f9e0,
    surface_muted: 0xe2e8f0a6,
    surface_glass: 0xffffffd9,
    surface_glass_strong: 0xffffffec,
    surface_glass_tint: 0xecfdf5e0,
    dock_bg: 0xffffffdb,
    dock_border: 0xfffffffa,

    border: 0x0f172a14,
    border_subtle: 0x0f172a0d,
    border_strong: 0x0f172a24,
    border_glass: 0xffffffeb,
    divider: 0x0f172a10,

    text_primary: 0x0f172a,
    text_secondary: 0x475569,
    text_muted: 0x64748b,
    text_on_accent: 0xffffff,

    accent: 0x10b981,
    accent_strong: 0x047857,
    accent_text: 0x047857,
    accent_grad_from: 0x10b981f5,
    accent_grad_to: 0x059669fa,
    accent_soft: 0x10b9811a,
    accent_soft_strong: 0x10b98129,
    accent_border: 0x10b98140,

    info_text: 0x0369a1,
    info_soft: 0x0284c71a,
    info_border: 0x0284c738,

    success_text: 0x047857,
    success_soft: 0x10b9811f,
    success_border: 0x10b98140,

    warning_text: 0xb45309,
    warning_soft: 0xf59e0b1f,
    warning_border: 0xd9770642,

    danger_text: 0xdc2626,
    danger_soft: 0xef44441a,
    danger_border: 0xef44443d,

    poster_bg: 0xe2e8f0ff,
    skeleton_bg: 0xe2e8f0cc,
    skeleton_hi: 0xf1f5f9ff,
    scrim_soft: 0x0f172a8a,
    scrim_strong: 0x0f172ac8,
    rating_bg: 0x0f172ab8,
    rating_text: 0xfef3c7,
    toast_bg: 0x0f172ae8,
    toast_border: 0xffffff24,
    toast_text: 0xf8fafc,
};

pub const DARK_PALETTE: Palette = Palette {
    is_dark: true,

    bg_top: 0x090f19,
    bg_mid: 0x0d1522,
    bg_bot: 0x0a1817,
    blob_primary: 0x10b98122,
    blob_secondary: 0x38bdf818,

    surface: 0x151f2ef0,
    surface_elevated: 0x1b2738ff,
    surface_subtle: 0x1e293bcc,
    surface_muted: 0x33415599,
    surface_glass: 0x162131d9,
    surface_glass_strong: 0x1c293cf0,
    surface_glass_tint: 0x0d2824e0,
    dock_bg: 0x141f2ee6,
    dock_border: 0xffffff22,

    border: 0xffffff1c,
    border_subtle: 0xffffff12,
    border_strong: 0xffffff2e,
    border_glass: 0xffffff24,
    divider: 0xffffff14,

    text_primary: 0xf1f5f9,
    text_secondary: 0xcbd5e1,
    text_muted: 0x94a3b8,
    text_on_accent: 0xffffff,

    accent: 0x34d399,
    accent_strong: 0x10b981,
    accent_text: 0x34d399,
    accent_grad_from: 0x10b981f5,
    accent_grad_to: 0x059669fa,
    accent_soft: 0x34d39924,
    accent_soft_strong: 0x34d39936,
    accent_border: 0x34d39952,

    info_text: 0x38bdf8,
    info_soft: 0x38bdf824,
    info_border: 0x38bdf84a,

    success_text: 0x34d399,
    success_soft: 0x34d39924,
    success_border: 0x34d3994d,

    warning_text: 0xfbbf24,
    warning_soft: 0xf59e0b26,
    warning_border: 0xf59e0b4d,

    danger_text: 0xf87171,
    danger_soft: 0xef444426,
    danger_border: 0xef44444d,

    poster_bg: 0x1e293bff,
    skeleton_bg: 0x1e293be0,
    skeleton_hi: 0x334155ff,
    scrim_soft: 0x020617a6,
    scrim_strong: 0x020617db,
    rating_bg: 0x020617cc,
    rating_text: 0xfde68a,
    toast_bg: 0x1e293bf5,
    toast_border: 0xffffff29,
    toast_text: 0xf8fafc,
};

#[inline]
pub fn palette(is_dark: bool) -> Palette {
    if is_dark {
        DARK_PALETTE
    } else {
        LIGHT_PALETTE
    }
}
