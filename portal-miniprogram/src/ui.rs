#![allow(dead_code)]
//! Single source of truth Mobile UI Component Library.
//! Rules enforced across every component:
//! - Strict 4px spacing grid (`SP_1..SP_12`)
//! - Symmetric padding & concentric inner corner radii (`inner_radius(R, p)`)
//! - Comfortable mobile touch targets (`40px` icon buttons, `44px` primary buttons)
//! - Official Kubai Icons only (Line & Duotone)
//! - Native Light + Dark mode via `Palette`

use crate::icons::*;
use crate::tokens::*;
use nsh_core::element::View;
use nsh_core::prelude::*;
use nsh_core::{KeyframeAnimation, Keyframes};

// ---------- Motion Helpers (Tip 011 + Tip 015 + Tip 027) ----------

/// Fast, responsive micro-interaction transition for buttons, chips, segments, and cards.
pub fn press_transition(el: View) -> View {
    el.transition()
        .duration(DUR_FAST)
        .ease_bezier(
            EASE_OUT_STRONG[0],
            EASE_OUT_STRONG[1],
            EASE_OUT_STRONG[2],
            EASE_OUT_STRONG[3],
        )
}

/// Smooth collapsible drawer & sibling layout transition (glides height/top with opacity/transform).
pub fn layout_drawer_transition(el: View) -> View {
    el.transition_all()
        .duration(DUR_MD)
        .ease_bezier(
            EASE_OUT_STRONG[0],
            EASE_OUT_STRONG[1],
            EASE_OUT_STRONG[2],
            EASE_OUT_STRONG[3],
        )
}

/// Smooth opacity-only backdrop fade entrance.
pub fn enter_fade(el: View, duration_ms: f32) -> View {
    el.animation(
        KeyframeAnimation::new(Keyframes::Pulse)
            .duration(duration_ms)
            .easing(EASE_OUT_SOFT)
            .iterations(1),
    )
}

/// Centered modal pop-in with gentle elastic settle (Tip 027 preset 2c).
pub fn enter_pop(el: View) -> View {
    el.animation(
        KeyframeAnimation::new(Keyframes::Ping)
            .duration(DUR_DIALOG)
            .easing(EASE_OUT_ELASTIC)
            .iterations(1),
    )
}

/// Top-edge drop-in for floating toasts and banners (Tip 027 preset 2i).
pub fn enter_drop(el: View) -> View {
    el.animation(
        KeyframeAnimation::new(Keyframes::Bounce)
            .duration(DUR_MD)
            .easing(EASE_OUT_ELASTIC)
            .iterations(1),
    )
}

/// Clean upward rise entrance for pages, tabs, expanding forms, and panel switches (Tip 027 preset 2g/2j).
pub fn enter_rise(el: View, duration_ms: f32) -> View {
    el.animation(
        KeyframeAnimation::new(Keyframes::Spin)
            .duration(duration_ms)
            .easing(EASE_OUT_STRONG)
            .iterations(1),
    )
}

// ---------- App Backdrop Canvas ----------

/// Full-screen themed Liquid Glass canvas with subtle ambient color blobs.
pub fn app_canvas(is_dark: bool, content: View) -> View {
    let p = palette(is_dark);
    view()
        .flex_1()
        .relative()
        .overflow_hidden()
        .bg_linear_to_b()
        .gradient_from(rgb(p.bg_top))
        .gradient_via(rgb(p.bg_mid))
        .gradient_to(rgb(p.bg_bot))
        .child(
            view()
                .absolute()
                .top(px(-96.0))
                .right(px(-72.0))
                .w(px(280.0))
                .h(px(280.0))
                .rounded(px(RAD_PILL))
                .bg(rgba(p.blob_primary))
                .pointer_events(PointerEvents::None),
        )
        .child(
            view()
                .absolute()
                .bottom(px(-112.0))
                .left(px(-88.0))
                .w(px(304.0))
                .h(px(304.0))
                .rounded(px(RAD_PILL))
                .bg(rgba(p.blob_secondary))
                .pointer_events(PointerEvents::None),
        )
        .child(content.relative())
}

// ---------- Surface Cards ----------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SurfaceKind {
    Glass,
    GlassStrong,
    GlassTint,
    Elevated,
    Subtle,
    Warning,
    Danger,
}

/// Applies themed surface fill, border, radius, and subtle depth shadow.
pub fn styled_surface(el: View, is_dark: bool, kind: SurfaceKind, radius: f32) -> View {
    let p = palette(is_dark);
    let (bg, border) = match kind {
        SurfaceKind::Glass => (p.surface_glass, p.border_glass),
        SurfaceKind::GlassStrong => (p.surface_glass_strong, p.border_glass),
        SurfaceKind::GlassTint => (p.surface_glass_tint, p.accent_border),
        SurfaceKind::Elevated => (p.surface_elevated, p.border),
        SurfaceKind::Subtle => (p.surface_subtle, p.border_subtle),
        SurfaceKind::Warning => (p.warning_soft, p.warning_border),
        SurfaceKind::Danger => (p.danger_soft, p.danger_border),
    };
    let styled = el
        .rounded(px(radius))
        .border_1()
        .border_color(rgba(border))
        .bg(rgba(bg));
    if matches!(
        kind,
        SurfaceKind::Glass | SurfaceKind::GlassStrong | SurfaceKind::GlassTint | SurfaceKind::Elevated
    ) {
        styled.shadow_sm()
    } else {
        styled
    }
}

/// Standard symmetric-padded card (`p = pad`, `rounded = radius`).
pub fn surface_card(is_dark: bool, kind: SurfaceKind, radius: f32, pad: f32) -> View {
    styled_surface(view().p(px(pad)), is_dark, kind, radius)
}

// ---------- Buttons & Icon Buttons ----------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

/// Fixed-height mobile button (`44px` standard or `36px` compact).
/// Optionally takes a fixed width to prevent layout shift during loading state changes (Tip 028).
pub fn action_button(
    is_dark: bool,
    label: impl Into<String>,
    icon: Option<IconName>,
    variant: ButtonVariant,
    compact: bool,
    on_press: impl Fn() + 'static,
) -> View {
    let p = palette(is_dark);
    let h = if compact { 36.0 } else { SP_11 };
    let px_pad = if compact { SP_3 } else { SP_4 };
    let rad = if compact { RAD_MD } else { RAD_PILL };
    let font_sz = if compact { TEXT_MD } else { TEXT_BASE };

    let mut base = press_transition(
        view()
            .h(px(h))
            .px(px(px_pad))
            .flex_row()
            .items_center()
            .justify_center()
            .gap(px(SP_2))
            .rounded(px(rad))
            .border_1(),
    )
    .active(|style| style.scale(0.97).opacity(0.82))
    .on_press(on_press);

    let (text_col, icon_tone) = match variant {
        ButtonVariant::Primary => {
            base = base
                .border_color(rgba(p.accent_border))
                .bg_linear_to_b()
                .gradient_from(rgba(p.accent_grad_from))
                .gradient_to(rgba(p.accent_grad_to))
                .shadow_sm();
            (p.text_on_accent, IconTone::OnSolid)
        }
        ButtonVariant::Secondary => {
            base = base
                .border_color(rgba(p.border))
                .bg(rgba(p.surface_glass_strong))
                .shadow_xs();
            (p.text_primary, IconTone::Primary)
        }
        ButtonVariant::Ghost => {
            base = base
                .border_color(rgba(p.border_subtle))
                .bg(rgba(p.surface_subtle));
            (p.text_secondary, IconTone::Muted)
        }
        ButtonVariant::Danger => {
            base = base
                .border_color(rgba(p.danger_border))
                .bg(rgba(p.danger_soft));
            (p.danger_text, IconTone::Danger)
        }
    };

    if let Some(ic) = icon {
        base = base.child(kubai_icon(ic, 16.0, icon_tone, is_dark));
    }
    base.child(
        text(label.into())
            .text_size(px(font_sz))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(text_col)),
    )
}

/// Mobile-friendly `40x40px` touch-target circular/squircle icon button.
pub fn icon_button(
    is_dark: bool,
    icon: IconName,
    tone: IconTone,
    on_press: impl Fn() + 'static,
) -> View {
    let p = palette(is_dark);
    press_transition(
        view()
            .w(px(SP_10))
            .h(px(SP_10))
            .items_center()
            .justify_center()
            .rounded(px(RAD_PILL))
            .border_1()
            .border_color(rgba(p.border_glass))
            .bg(rgba(p.surface_glass_strong))
            .shadow_xs(),
    )
    .active(|style| style.scale(0.90).opacity(0.78))
    .on_press(on_press)
        .child(kubai_icon(icon, 18.0, tone, is_dark))
}

/// Compact `36x36px` icon button for dense bars (calendar month nav, search clear).
pub fn compact_icon_button(
    is_dark: bool,
    icon: IconName,
    tone: IconTone,
    radius: f32,
    on_press: impl Fn() + 'static,
) -> View {
    let p = palette(is_dark);
    press_transition(
        view()
            .w(px(36.0))
            .h(px(36.0))
            .items_center()
            .justify_center()
            .rounded(px(radius))
            .border_1()
            .border_color(rgba(p.border_subtle))
            .bg(rgba(p.surface_subtle)),
    )
    .active(|style| style.scale(0.90).opacity(0.78))
    .on_press(on_press)
        .child(kubai_icon(icon, 16.0, tone, is_dark))
}

// ---------- Badges & Rating Pill ----------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BadgeTone {
    Accent,
    Info,
    Success,
    Warning,
    Danger,
    Neutral,
}

pub fn status_badge(is_dark: bool, label: impl Into<String>, tone: BadgeTone) -> View {
    let p = palette(is_dark);
    let (bg, border, fg) = match tone {
        BadgeTone::Accent => (p.accent_soft, p.accent_border, p.accent_text),
        BadgeTone::Info => (p.info_soft, p.info_border, p.info_text),
        BadgeTone::Success => (p.success_soft, p.success_border, p.success_text),
        BadgeTone::Warning => (p.warning_soft, p.warning_border, p.warning_text),
        BadgeTone::Danger => (p.danger_soft, p.danger_border, p.danger_text),
        BadgeTone::Neutral => (p.surface_subtle, p.border_subtle, p.text_secondary),
    };
    view()
        .px(px(SP_2))
        .py(px(SP_1))
        .rounded(px(RAD_SM))
        .border_1()
        .border_color(rgba(border))
        .bg(rgba(bg))
        .child(
            text(label.into())
                .text_size(px(TEXT_XS))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(fg)),
        )
}

/// Overlay rating pill on poster cards using official Kubai filled amber Star icon.
pub fn rating_pill(is_dark: bool, vote: f64) -> View {
    let p = palette(is_dark);
    view()
        .flex_row()
        .items_center()
        .gap(px(SP_1))
        .px(px(SP_2))
        .py(px(SP_1))
        .rounded(px(RAD_SM))
        .bg(rgba(p.rating_bg))
        .child(kubai_icon_filled(IconName::Star, 11.0, IconTone::Amber, is_dark))
        .child(
            text(format!("{vote:.1}"))
                .text_size(px(TEXT_XS))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.rating_text)),
        )
}

/// Inline rating row for detail/list cards using official Kubai Star icon.
pub fn rating_inline(is_dark: bool, vote: f64) -> View {
    let p = palette(is_dark);
    view()
        .flex_row()
        .items_center()
        .gap(px(SP_1))
        .child(kubai_icon_filled(IconName::Star, 13.0, IconTone::Amber, is_dark))
        .child(
            text(format!("{vote:.1}"))
                .text_size(px(TEXT_SM))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.warning_text)),
        )
}

// ---------- Choice Controls: Segmented Control & Chips (Tip 020) ----------

/// Track container for segmented controls (concentric pill-in-pill).
pub fn segment_track(is_dark: bool) -> View {
    let p = palette(is_dark);
    view()
        .flex_row()
        .items_center()
        .p(px(SP_1))
        .gap(px(SP_1))
        .rounded(px(RAD_PILL))
        .border_1()
        .border_color(rgba(p.border_subtle))
        .bg(rgba(p.surface_subtle))
}

/// Single option inside `segment_track`. Concentric pill radius = `inner_radius(RAD_PILL, SP_1) = RAD_PILL`.
pub fn segment_item(
    is_dark: bool,
    label: impl Into<String>,
    icon: Option<IconName>,
    active: impl Fn() -> bool + Copy + 'static,
    expand: bool,
    on_press: impl Fn() + 'static,
) -> View {
    let p = palette(is_dark);
    let inner_r = inner_radius(RAD_PILL, SP_1);
    let active_bg = if is_dark {
        p.accent_soft
    } else {
        p.surface_elevated
    };
    let mut item = view()
        .h(px(36.0))
        .px(px(SP_3))
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(SP_1))
        .rounded(px(inner_r))
        .border_1()
        .border_color(move || {
            if active() {
                rgba(p.accent_border)
            } else {
                rgba(0x00000000)
            }
        })
        .bg(move || {
            if active() {
                rgba(active_bg)
            } else {
                rgba(0x00000000)
            }
        });
    item = press_transition(item)
        .active(|style| style.scale(0.96).opacity(0.82))
        .on_press(on_press);
    if expand {
        item = item.flex_1();
    }
    if let Some(ic) = icon {
        item = item.child(when(
            move || active(),
            move || kubai_icon(ic, 15.0, IconTone::Accent, is_dark),
        ));
        item = item.child(when(
            move || !active(),
            move || kubai_icon(ic, 15.0, IconTone::Muted, is_dark),
        ));
    }
    let label_str = label.into();
    if !label_str.is_empty() {
        item = item.child(
            text(label_str)
                .text_size(px(TEXT_MD))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    if active() {
                        rgb(p.accent_text)
                    } else {
                        rgb(p.text_muted)
                    }
                }),
        );
    }
    item
}

/// Unified filter/selection chip (`36px` height, 4px grid).
pub fn filter_chip(
    is_dark: bool,
    label: impl Into<String>,
    active: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> View {
    let p = palette(is_dark);
    view()
        .h(px(36.0))
        .px(px(SP_3))
        .items_center()
        .justify_center()
        .rounded(px(RAD_PILL))
        .border_1()
        .border_color(move || {
            if active() {
                rgba(p.accent_border)
            } else {
                rgba(p.border)
            }
        })
        .bg(move || {
            if active() {
                rgba(p.accent_soft_strong)
            } else {
                rgba(p.surface_glass)
            }
        })
        .transition()
        .duration(DUR_FAST)
        .ease_bezier(
            EASE_OUT_STRONG[0],
            EASE_OUT_STRONG[1],
            EASE_OUT_STRONG[2],
            EASE_OUT_STRONG[3],
        )
        .active(|style| style.scale(0.95).opacity(0.82))
        .on_press(on_press)
        .child(
            text(label.into())
                .text_size(px(TEXT_MD))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    if active() {
                        rgb(p.accent_text)
                    } else {
                        rgb(p.text_secondary)
                    }
                }),
        )
}

// ---------- Empty State (Tip 022: No Emojis, Kubai Duotone + Optional Action CTA) ----------

pub fn empty_state_card(
    is_dark: bool,
    icon: DuotoneIcon,
    title: impl Into<String>,
    description: impl Into<String>,
    primary_action: Option<(String, Box<dyn Fn() + 'static>)>,
    secondary_action: Option<(String, Box<dyn Fn() + 'static>)>,
) -> View {
    let p = palette(is_dark);
    let mut box_el = surface_card(is_dark, SurfaceKind::Glass, RAD_XL, SP_6)
        .w_full()
        .items_center()
        .gap(px(SP_3))
        .child(
            view()
                .w(px(64.0))
                .h(px(64.0))
                .items_center()
                .justify_center()
                .rounded(px(RAD_LG))
                .border_1()
                .border_color(rgba(p.border_subtle))
                .bg(rgba(p.surface_subtle))
                .child(kubai_duotone(icon, 36.0, is_dark)),
        )
        .child(
            text(title.into())
                .text_size(px(TEXT_LG))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.text_primary))
                .text_center(),
        )
        .child(
            text(description.into())
                .text_size(px(TEXT_MD))
                .line_height(px(20.0))
                .text_color(rgb(p.text_muted))
                .text_center(),
        );

    if primary_action.is_some() || secondary_action.is_some() {
        let mut actions = view()
            .pt(px(SP_2))
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_center()
            .gap(px(SP_2));
        if let Some((label, cb)) = primary_action {
            actions = actions.child(action_button(
                is_dark,
                label,
                None,
                ButtonVariant::Primary,
                false,
                move || cb(),
            ));
        }
        if let Some((label, cb)) = secondary_action {
            actions = actions.child(action_button(
                is_dark,
                label,
                None,
                ButtonVariant::Secondary,
                false,
                move || cb(),
            ));
        }
        box_el = box_el.child(actions);
    }

    enter_rise(box_el, DUR_MD)
}

// ---------- Error Banner ----------

pub fn error_banner_card(
    is_dark: bool,
    message: impl Into<String>,
    retry_label: impl Into<String>,
    on_retry: impl Fn() + 'static,
) -> View {
    let p = palette(is_dark);
    let inner_r = inner_radius(RAD_XL, SP_3);
    enter_drop(
        styled_surface(view().p(px(SP_3)), is_dark, SurfaceKind::Danger, RAD_XL)
            .flex_row()
            .items_center()
            .gap(px(SP_3)),
    )
        .child(kubai_icon(IconName::Alert, 18.0, IconTone::Danger, is_dark))
        .child(
            text(message.into())
                .flex_1()
                .text_size(px(TEXT_MD))
                .line_height(px(20.0))
                .text_color(rgb(p.danger_text)),
        )
        .child(
            view()
                .h(px(36.0))
                .px(px(SP_3))
                .items_center()
                .justify_center()
                .rounded(px(inner_r))
                .border_1()
                .border_color(rgba(p.danger_border))
                .bg(rgba(p.surface_elevated))
                .transition()
                .duration(DUR_FAST)
                .ease_bezier(
                    EASE_OUT_STRONG[0],
                    EASE_OUT_STRONG[1],
                    EASE_OUT_STRONG[2],
                    EASE_OUT_STRONG[3],
                )
                .active(|style| style.scale(0.95).opacity(0.80))
                .on_press(on_retry)
                .child(
                    text(retry_label.into())
                        .text_size(px(TEXT_MD))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(p.danger_text)),
                ),
        )
}

// ---------- Skeleton Loaders (Tip 017 + Tip 028: Match Real Geometry, Zero Layout Shift) ----------

pub fn skeleton_box(is_dark: bool, w: Option<f32>, h: f32, radius: f32) -> View {
    let p = palette(is_dark);
    let mut el = view().h(px(h)).rounded(px(radius)).bg(rgba(p.skeleton_bg)).animate_pulse();
    if let Some(width) = w {
        el = el.w(px(width));
    } else {
        el = el.w_full();
    }
    el
}

/// 3-column poster grid skeleton matching real media cards.
pub fn skeleton_poster_grid(is_dark: bool, rows: usize) -> View {
    let mut container = view().gap(px(SP_4));
    for _ in 0..rows {
        let mut row = view().flex_row().gap(px(SP_3));
        for _ in 0..3 {
            row = row.child(
                view()
                    .flex_1()
                    .min_w(px(0.0))
                    .gap(px(SP_2))
                    .child(skeleton_box(is_dark, None, 152.0, RAD_MD))
                    .child(skeleton_box(is_dark, None, 14.0, RAD_XS))
                    .child(skeleton_box(is_dark, Some(52.0), 12.0, RAD_XS)),
            );
        }
        container = container.child(row);
    }
    container
}

/// Vertical list card skeleton matching subscription/search cards.
pub fn skeleton_media_list(is_dark: bool, rows: usize) -> View {
    let mut container = view().gap(px(SP_3));
    for _ in 0..rows {
        let inner_r = inner_radius(RAD_XL, SP_3);
        container = container.child(
            surface_card(is_dark, SurfaceKind::Glass, RAD_XL, SP_3)
                .flex_row()
                .gap(px(SP_3))
                .child(skeleton_box(is_dark, Some(72.0), 104.0, inner_r))
                .child(
                    view()
                        .flex_1()
                        .justify_center()
                        .gap(px(SP_2))
                        .child(skeleton_box(is_dark, None, 16.0, RAD_XS))
                        .child(skeleton_box(is_dark, Some(120.0), 12.0, RAD_XS))
                        .child(skeleton_box(is_dark, Some(88.0), 12.0, RAD_XS)),
                ),
        );
    }
    container
}

/// Horizontal rail skeleton matching home trending rows.
pub fn skeleton_home_rail(is_dark: bool) -> View {
    let mut row = view().flex_row().gap(px(SP_3));
    for _ in 0..3 {
        row = row.child(
            view()
                .w(px(116.0))
                .gap(px(SP_2))
                .child(skeleton_box(is_dark, Some(116.0), 168.0, RAD_MD))
                .child(skeleton_box(is_dark, Some(96.0), 14.0, RAD_XS)),
        );
    }
    view()
        .gap(px(SP_3))
        .child(skeleton_box(is_dark, Some(96.0), 18.0, RAD_XS))
        .child(row)
}

// ---------- Centered Confirmation Modal Dialog (Tip 009 + Tip 004) ----------

/// Centered modal confirmation dialog for high-impact destructive actions.
/// Outer card uses `RAD_3XL` (28px) with symmetric `SP_4` (16px) padding so inner action buttons
/// sit on strictly concentric `inner_radius(RAD_3XL, SP_4) = RAD_MD` (12px) corners.
#[allow(clippy::too_many_arguments)]
pub fn confirm_dialog(
    is_dark: bool,
    icon: IconName,
    title: impl Into<String>,
    message: impl Into<String>,
    error: Signal<String>,
    confirm_label: impl Into<String>,
    cancel_label: impl Into<String>,
    busy: Signal<bool>,
    on_cancel: impl Fn() + Copy + 'static,
    on_confirm: impl Fn() + 'static,
) -> View {
    let p = palette(is_dark);
    let inner_r = inner_radius(RAD_3XL, SP_4);
    let danger_solid = 0xdc2626_u32;

    view()
        .absolute()
        .inset(px(0.0))
        .items_center()
        .justify_center()
        .px(px(SP_6))
        .child(
            enter_fade(
                view()
                    .absolute()
                    .inset(px(0.0))
                    .bg(rgba(p.scrim_soft)),
                180.0,
            )
            .on_press(on_cancel),
        )
        .child(
            enter_pop(surface_card(is_dark, SurfaceKind::Elevated, RAD_3XL, SP_4))
                .relative()
                .w_full()
                .border_color(rgba(p.border_strong))
                .shadow_md()
                .gap(px(SP_4))
                .on_press(|| {})
                .child(
                    view()
                        .px(px(SP_1))
                        .pt(px(SP_1))
                        .gap(px(SP_2))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap(px(SP_3))
                                .child(
                                    view()
                                        .w(px(36.0))
                                        .h(px(36.0))
                                        .flex_shrink_0()
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(RAD_PILL))
                                        .border_1()
                                        .border_color(rgba(p.danger_border))
                                        .bg(rgba(p.danger_soft))
                                        .child(kubai_icon(icon, 18.0, IconTone::Danger, is_dark)),
                                )
                                .child(
                                    text(title.into())
                                        .flex_1()
                                        .text_size(px(TEXT_LG))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.text_primary)),
                                ),
                        )
                        .child(
                            text(message.into())
                                .text_size(px(TEXT_MD))
                                .line_height(px(20.0))
                                .text_color(rgb(p.text_secondary)),
                        )
                        .child(when(
                            move || !error.get().trim().is_empty(),
                            move || {
                                styled_surface(
                                    view().px(px(SP_3)).py(px(SP_2)),
                                    is_dark,
                                    SurfaceKind::Danger,
                                    inner_r,
                                )
                                .child(
                                    text(move || error.get())
                                        .text_size(px(TEXT_SM))
                                        .line_height(px(18.0))
                                        .text_color(rgb(p.danger_text)),
                                )
                            },
                        )),
                )
                .child(
                    view()
                        .flex_row()
                        .gap(px(SP_3))
                        .child(
                            view()
                                .flex_1()
                                .h(px(SP_11))
                                .items_center()
                                .justify_center()
                                .rounded(px(inner_r))
                                .border_1()
                                .border_color(rgba(p.border))
                                .bg(rgba(p.surface_subtle))
                                .transition()
                                .duration(DUR_FAST)
                                .ease_bezier(
                                    EASE_OUT_STRONG[0],
                                    EASE_OUT_STRONG[1],
                                    EASE_OUT_STRONG[2],
                                    EASE_OUT_STRONG[3],
                                )
                                .style_when(move || busy.get(), |st| st.opacity(0.55))
                                .active(|style| style.scale(0.97).opacity(0.82))
                                .on_press(on_cancel)
                                .child(
                                    text(cancel_label.into())
                                        .text_size(px(TEXT_BASE))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(p.text_primary)),
                                ),
                        )
                        .child(
                            view()
                                .flex_1()
                                .h(px(SP_11))
                                .items_center()
                                .justify_center()
                                .rounded(px(inner_r))
                                .bg(rgb(danger_solid))
                                .transition()
                                .duration(DUR_FAST)
                                .ease_bezier(
                                    EASE_OUT_STRONG[0],
                                    EASE_OUT_STRONG[1],
                                    EASE_OUT_STRONG[2],
                                    EASE_OUT_STRONG[3],
                                )
                                .style_when(move || busy.get(), |st| st.opacity(0.55))
                                .active(|style| style.scale(0.97).opacity(0.82))
                                .on_press(on_confirm)
                                .child(
                                    text(confirm_label.into())
                                        .text_size(px(TEXT_BASE))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(p.text_on_accent)),
                                ),
                        ),
                ),
        )
}

// ---------- Unified Floating Toast (Tip 016) ----------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToastTone {
    Success,
    Info,
    Error,
}

pub fn toast_banner(is_dark: bool, tone: ToastTone, message: String) -> View {
    let p = palette(is_dark);
    let (icon, icon_tone) = match tone {
        ToastTone::Success => (IconName::CheckCircle, IconTone::Accent),
        ToastTone::Info => (IconName::Info, IconTone::OnSolid),
        ToastTone::Error => (IconName::Alert, IconTone::Danger),
    };
    view()
        .absolute()
        .top(px(SP_4))
        .left(px(PAGE_X))
        .right(px(PAGE_X))
        .items_center()
        .pointer_events(PointerEvents::None)
        .child(
            enter_drop(
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(SP_2))
                    .px(px(SP_4))
                    .py(px(SP_3))
                    .rounded(px(RAD_PILL))
                    .border_1()
                    .border_color(rgba(p.toast_border))
                    .bg(rgba(p.toast_bg))
                    .shadow_md(),
            )
                .child(kubai_icon(icon, 16.0, icon_tone, is_dark))
                .child(
                    text(message)
                        .text_size(px(TEXT_MD))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(p.toast_text)),
                ),
        )
}
