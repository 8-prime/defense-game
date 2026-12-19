//! Colours and small pieces shared by everything in the HUD.

use bevy::prelude::*;

pub const PANEL: Color = Color::srgba(0.075, 0.085, 0.095, 0.985);
pub const PANEL_BORDER: Color = Color::srgb(0.22, 0.24, 0.26);

pub const CARD: Color = Color::srgb(0.15, 0.165, 0.18);
pub const CARD_HOVERED: Color = Color::srgb(0.21, 0.23, 0.25);
pub const CARD_PRESSED: Color = Color::srgb(0.11, 0.12, 0.13);
pub const CARD_SELECTED: Color = Color::srgb(0.29, 0.22, 0.12);

/// Currency and whatever is selected.
pub const ACCENT: Color = Color::srgb(1.0, 0.71, 0.26);

pub const TEXT: Color = Color::srgb(0.93, 0.94, 0.95);
pub const TEXT_MUTED: Color = Color::srgb(0.62, 0.65, 0.68);
/// A price the player can't pay.
pub const TEXT_UNAFFORDABLE: Color = Color::srgb(0.95, 0.42, 0.38);

/// Anything that removes buildings.
pub const DESTROY: Color = Color::srgb(0.9, 0.3, 0.25);

/// The currency symbol: a small gem, drawn as a square standing on its corner.
pub fn currency_gem(size: f32) -> impl Bundle {
    (
        Node {
            width: px(size),
            height: px(size),
            border_radius: BorderRadius::all(px(size * 0.2)),
            ..default()
        },
        UiTransform::from_rotation(Rot2::degrees(45.0)),
        BackgroundColor(ACCENT),
    )
}
