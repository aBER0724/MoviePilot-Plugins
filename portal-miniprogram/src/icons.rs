#![allow(dead_code)]
//! Single source of truth for Kubai Icons (MIT, https://github.com/kubai087/kubai-icons).
//! Every icon in the app flows through `kubai_icon(...)` or `kubai_duotone(...)` —
//! zero emojis, zero raw Unicode symbol characters.

use nsh_core::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IconName {
    Home,
    Bookmark,
    Film,
    User,
    Search,
    Refresh,
    ChevronLeft,
    ChevronRight,
    ChevronUp,
    ChevronDown,
    ArrowRight,
    ArrowUpRight,
    Close,
    LayoutGrid,
    LayoutList,
    Calendar,
    Clock,
    Star,
    Sun,
    Moon,
    Monitor,
    Globe,
    LogOut,
    Copy,
    Check,
    Alert,
    CheckCircle,
    Info,
    Sliders,
    Play,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IconTone {
    /// Adapts to current theme: slate-800 (light) / slate-100 (dark).
    Primary,
    /// Adapts to current theme: slate-500 (light) / slate-400 (dark).
    Muted,
    /// Emerald brand accent (auto-brightens in dark mode).
    Accent,
    /// Pure white (for accent/danger pills and dark media overlays).
    OnSolid,
    /// Semantic error/destructive red.
    Danger,
    /// Semantic warning amber.
    Warning,
    /// Filled gold star for ratings.
    Amber,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DuotoneIcon {
    Popcorn,
    Inbox,
    Clapperboard,
    Flame,
    Server,
    Search,
    Upgrade,
}

fn line_slug(name: IconName) -> &'static str {
    match name {
        IconName::Home => "home",
        IconName::Bookmark => "bookmark",
        IconName::Film => "film",
        IconName::User => "user",
        IconName::Search => "search",
        IconName::Refresh => "rotate-cw",
        IconName::ChevronLeft => "chevron-left",
        IconName::ChevronRight => "chevron-right",
        IconName::ChevronUp => "chevron-up",
        IconName::ChevronDown => "chevron-down",
        IconName::ArrowRight => "arrow-right",
        IconName::ArrowUpRight => "arrow-up-right",
        IconName::Close => "x",
        IconName::LayoutGrid => "layout-grid",
        IconName::LayoutList => "layout-list",
        IconName::Calendar => "calendar",
        IconName::Clock => "clock",
        IconName::Star => "star",
        IconName::Sun => "sun",
        IconName::Moon => "moon",
        IconName::Monitor => "monitor",
        IconName::Globe => "globe",
        IconName::LogOut => "log-out",
        IconName::Copy => "copy",
        IconName::Check => "check",
        IconName::Alert => "circle-alert",
        IconName::CheckCircle => "circle-check",
        IconName::Info => "info",
        IconName::Sliders => "sliders",
        IconName::Play => "play",
    }
}

fn duotone_slug(name: DuotoneIcon) -> &'static str {
    match name {
        DuotoneIcon::Popcorn => "popcorn",
        DuotoneIcon::Inbox => "inbox",
        DuotoneIcon::Clapperboard => "clapperboard",
        DuotoneIcon::Flame => "flame",
        DuotoneIcon::Server => "server",
        DuotoneIcon::Search => "search",
        DuotoneIcon::Upgrade => "circle-arrow-up",
    }
}

pub fn line_icon_asset(name: IconName, filled: bool, tone: IconTone, is_dark: bool) -> String {
    let variant = if filled || matches!(name, IconName::Star | IconName::Play) {
        "fill"
    } else {
        "line"
    };
    let tone_slug = match tone {
        IconTone::Primary => {
            if is_dark {
                "dark"
            } else {
                "light"
            }
        }
        IconTone::Muted => {
            if is_dark {
                "muted-dark"
            } else {
                "muted-light"
            }
        }
        IconTone::Accent => {
            if is_dark {
                "accent-dark"
            } else {
                "accent"
            }
        }
        IconTone::OnSolid => "white",
        IconTone::Danger => "danger",
        IconTone::Warning => "warning",
        IconTone::Amber => "amber",
    };
    format!("asset:/icons/kb-{}-{}-{}.png", line_slug(name), variant, tone_slug)
}

pub fn duotone_icon_asset(name: DuotoneIcon, is_dark: bool) -> String {
    let mode = if is_dark { "dark" } else { "light" };
    format!("asset:/icons/kb-duo-{}-{}.png", duotone_slug(name), mode)
}

/// Renders an official Kubai Line/Fill icon at an exact square size.
pub fn kubai_icon(
    name: IconName,
    size: f32,
    tone: IconTone,
    is_dark: bool,
) -> impl IntoElement {
    image(line_icon_asset(name, false, tone, is_dark))
        .w(px(size))
        .h(px(size))
        .object_fit(ResizeMode::Contain)
}

/// Renders a filled active Kubai icon (e.g. active dock tab).
pub fn kubai_icon_filled(
    name: IconName,
    size: f32,
    tone: IconTone,
    is_dark: bool,
) -> impl IntoElement {
    image(line_icon_asset(name, true, tone, is_dark))
        .w(px(size))
        .h(px(size))
        .object_fit(ResizeMode::Contain)
}

/// Renders an official Kubai Duotone two-tone icon (for empty states & media placeholders).
pub fn kubai_duotone(name: DuotoneIcon, size: f32, is_dark: bool) -> impl IntoElement {
    image(duotone_icon_asset(name, is_dark))
        .w(px(size))
        .h(px(size))
        .object_fit(ResizeMode::Contain)
}
