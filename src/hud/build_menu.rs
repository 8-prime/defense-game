//! The buttons that pick a building to place, and the one for destroying them.

use bevy::{
    picking::hover::Hovered,
    prelude::*,
    ui::Pressed,
    ui_widgets::{Activate, Button},
};

use crate::{
    construction::placement::{PlacementState, begin_placement},
    currency::Currency,
    hud::theme,
    state::{GameState, InteractionMode},
    towers::{TowerAssets, tower_type::TowerType},
};

pub fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (style_buttons, style_affordability, update_name_label)
            .run_if(in_state(GameState::Playing)),
    );
    app.add_observer(handle_tower_button);
    app.add_observer(handle_destroy_button);
}

#[derive(Component)]
pub struct TowerButton(pub TowerType);

/// Toggles [`InteractionMode::Destroying`].
#[derive(Component)]
pub struct DestroyButton;

#[derive(Component)]
struct TowerIcon(TowerType);

#[derive(Component)]
struct PriceText(TowerType);

/// Names the hovered button, or else explains what a press on the world does now.
#[derive(Component)]
struct NameLabel;

#[derive(Component)]
struct NameLabelText;

pub fn spawn_build_menu(bar: &mut ChildSpawnerCommands, tower_assets: &TowerAssets) {
    bar.spawn((
        Name::new("Build Menu"),
        Node {
            column_gap: px(8),
            ..default()
        },
    ))
    .with_children(|menu| {
        for tower_type in TowerType::ALL {
            let Some(visuals) = tower_assets.towers.get(&tower_type) else {
                continue;
            };
            spawn_tower_button(menu, tower_type, visuals.icon.clone());
        }
        spawn_destroy_button(menu);
    });
}

/// What every button in the menu looks like.
fn card() -> impl Bundle {
    (
        Hovered::default(),
        Node {
            width: px(80),
            height: px(92),
            padding: UiRect::all(px(4)),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(9)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        },
        BackgroundColor(theme::CARD),
        BorderColor::all(Color::NONE),
    )
}

fn spawn_tower_button(menu: &mut ChildSpawnerCommands, tower_type: TowerType, icon: Handle<Image>) {
    menu.spawn((
        Name::new(format!("{tower_type:?} Button")),
        Button,
        TowerButton(tower_type),
        card(),
    ))
    .with_children(|button| {
        button.spawn((
            TowerIcon(tower_type),
            ImageNode::new(icon),
            Node {
                width: px(64),
                height: px(64),
                ..default()
            },
        ));
        button
            .spawn(Node {
                align_items: AlignItems::Center,
                column_gap: px(6),
                ..default()
            })
            .with_children(|price| {
                price.spawn(theme::currency_gem(7.0));
                price.spawn((
                    PriceText(tower_type),
                    Text::new(tower_type.define().price.to_string()),
                    TextFont::from_font_size(14.0),
                    TextColor(theme::TEXT_MUTED),
                ));
            });
    });
}

fn spawn_destroy_button(menu: &mut ChildSpawnerCommands) {
    menu.spawn((Name::new("Destroy Button"), Button, DestroyButton, card()))
        .with_children(|button| {
            // A cross made of two bars, in place of an icon.
            button
                .spawn(Node {
                    width: px(64),
                    height: px(64),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                })
                .with_children(|icon| {
                    for degrees in [45.0, -45.0] {
                        icon.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                width: px(46),
                                height: px(7),
                                border_radius: BorderRadius::all(px(3)),
                                ..default()
                            },
                            UiTransform::from_rotation(Rot2::degrees(degrees)),
                            BackgroundColor(theme::DESTROY),
                        ));
                    }
                });
            button.spawn((
                Text::new("Destroy"),
                TextFont::from_font_size(14.0),
                TextColor(theme::TEXT_MUTED),
            ));
        });
}

pub fn spawn_name_label(hud: &mut ChildSpawnerCommands) {
    hud.spawn((
        Name::new("Building Name"),
        NameLabel,
        Node {
            padding: UiRect::axes(px(12), px(5)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(8)),
            ..default()
        },
        BackgroundColor(theme::PANEL),
        BorderColor::all(theme::PANEL_BORDER),
        Visibility::Hidden,
        Pickable::IGNORE,
    ))
    .with_child((
        NameLabelText,
        Text::default(),
        TextFont::from_font_size(14.0),
        TextColor(theme::TEXT),
        Pickable::IGNORE,
    ));
}

fn selected_tower(placement: &PlacementState) -> Option<TowerType> {
    placement.active.as_ref().map(|active| active.tower_type)
}

fn style_buttons(
    placement: Res<PlacementState>,
    mode: Res<State<InteractionMode>>,
    buttons: Query<
        (
            Option<&TowerButton>,
            &Hovered,
            Has<Pressed>,
            &mut BackgroundColor,
            &mut BorderColor,
        ),
        Or<(With<TowerButton>, With<DestroyButton>)>,
    >,
) {
    let selected = selected_tower(&placement);

    for (button, hovered, pressed, mut background, mut border) in buttons {
        let is_selected = match button {
            Some(button) => selected == Some(button.0),
            None => *mode.get() == InteractionMode::Destroying,
        };

        background.set_if_neq(BackgroundColor(if pressed {
            theme::CARD_PRESSED
        } else if is_selected {
            theme::CARD_SELECTED
        } else if hovered.0 {
            theme::CARD_HOVERED
        } else {
            theme::CARD
        }));
        border.set_if_neq(BorderColor::all(if is_selected {
            theme::ACCENT
        } else {
            Color::NONE
        }));
    }
}

/// Fades the icon and marks the price of every building the player can't pay for.
fn style_affordability(
    currency: Res<Currency>,
    icons: Query<(&TowerIcon, &mut ImageNode)>,
    prices: Query<(&PriceText, &mut TextColor)>,
) {
    if !currency.is_changed() {
        return;
    }

    let affordable = |tower_type: TowerType| tower_type.define().price <= currency.0;

    for (icon, mut image) in icons {
        let alpha = if affordable(icon.0) { 1.0 } else { 0.35 };
        image.color = Color::WHITE.with_alpha(alpha);
    }
    for (price, mut color) in prices {
        color.0 = if affordable(price.0) {
            theme::TEXT_MUTED
        } else {
            theme::TEXT_UNAFFORDABLE
        };
    }
}

fn update_name_label(
    placement: Res<PlacementState>,
    mode: Res<State<InteractionMode>>,
    tower_buttons: Query<(&TowerButton, &Hovered)>,
    destroy_button: Single<&Hovered, With<DestroyButton>>,
    mut label: Single<&mut Visibility, With<NameLabel>>,
    mut text: Single<&mut Text, With<NameLabelText>>,
) {
    let hovered = tower_buttons
        .iter()
        .find(|(_, hovered)| hovered.0)
        .map(|(button, _)| button.0);

    let description = if let Some(tower_type) = hovered {
        Some(tower_type.define().name)
    } else if destroy_button.0 {
        Some("Destroy buildings")
    } else if *mode.get() == InteractionMode::Destroying {
        Some("Click buildings to destroy them, Esc to stop")
    } else {
        placement
            .active
            .as_ref()
            .map(|active| match active.tower_type {
                TowerType::Conveyor if active.route.is_empty() => "Conveyor: click where it starts",
                TowerType::Conveyor => {
                    "Click to build, Shift+click to pin a corner, Esc to start over"
                }
                tower_type => tower_type.define().name,
            })
    };

    // Hidden rather than removed from the layout, so nothing moves when it appears.
    let Some(description) = description else {
        label.set_if_neq(Visibility::Hidden);
        return;
    };
    label.set_if_neq(Visibility::Inherited);
    text.set_if_neq(Text::new(description));
}

fn handle_tower_button(
    event: On<Activate>,
    buttons: Query<&TowerButton>,
    mut placement_state: ResMut<PlacementState>,
    mut mode: ResMut<NextState<InteractionMode>>,
    mut commands: Commands,
    assets: Res<TowerAssets>,
) {
    let Ok(button) = buttons.get(event.entity) else {
        return;
    };

    let tower_type = button.0;

    let already_selected = placement_state
        .active
        .as_ref()
        .is_some_and(|active| active.tower_type == tower_type);

    if already_selected {
        mode.set(InteractionMode::Normal);
    } else {
        begin_placement(
            &mut commands,
            &mut placement_state,
            &mut mode,
            &assets,
            tower_type,
        );
    }
}

fn handle_destroy_button(
    event: On<Activate>,
    buttons: Query<(), With<DestroyButton>>,
    mode: Res<State<InteractionMode>>,
    mut next_mode: ResMut<NextState<InteractionMode>>,
) {
    if !buttons.contains(event.entity) {
        return;
    }
    next_mode.set(match mode.get() {
        InteractionMode::Destroying => InteractionMode::Normal,
        InteractionMode::Normal | InteractionMode::Placing => InteractionMode::Destroying,
    });
}
