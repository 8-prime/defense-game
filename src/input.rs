//! Turns pointer input into presses and positions on the hex grid.
//!
//! Nothing in here knows what a press is for. Each feature observes [`WorldPress`]
//! itself and uses [`InteractionMode`](crate::state::InteractionMode) to decide
//! whether the press is meant for it.

use bevy::{prelude::*, window::PrimaryWindow};

use crate::{
    grid::{hex::Hex, hex_layout::HexLayout},
    state::GameState,
};

pub fn plugin(app: &mut App) {
    app.insert_resource(CursorHex(None));
    app.add_systems(
        Update,
        update_cursor_hex.run_if(in_state(GameState::Playing)),
    );
    app.add_observer(press_world.run_if(in_state(GameState::Playing)));
}

/// The primary button was pressed on the world, with no UI in the way.
#[derive(Event, Clone, Copy, Debug)]
pub struct WorldPress {
    pub hex: Hex,
}

/// The hex under the cursor. `None` while the cursor is outside the window.
#[derive(Resource)]
pub struct CursorHex(pub Option<Hex>);

/// The hex shown at `position` in the window. It may lie outside the grid.
fn hex_at(
    position: Vec2,
    camera: &Camera,
    camera_transform: &GlobalTransform,
    layout: &HexLayout,
) -> Option<Hex> {
    let ray = camera.viewport_to_world(camera_transform, position).ok()?;
    let ground = ray.plane_intersection_point(Vec3::ZERO, InfinitePlane3d::new(Vec3::Y))?;
    Some(layout.world_to_hex(ground))
}

pub fn update_cursor_hex(
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    layout: Res<HexLayout>,
    mut cursor_hex: ResMut<CursorHex>,
) {
    let (camera, camera_transform) = *camera;
    cursor_hex.0 = window
        .cursor_position()
        .and_then(|cursor| hex_at(cursor, camera, camera_transform, &layout));
}

/// Triggers a [`WorldPress`] for presses that hit the window itself.
///
/// Picking only targets the window when no UI is in front of it. Presses on UI still
/// bubble up to the window, so it is the original target that has to be the window.
fn press_world(
    press: On<PointerPress>,
    windows: Query<(), With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<Camera3d>>,
    layout: Res<HexLayout>,
    mut commands: Commands,
) {
    if press.button != PointerButton::Primary || !windows.contains(press.original_event_target()) {
        return;
    }

    let (camera, camera_transform) = *camera;
    if let Some(hex) = hex_at(press.pointer.position, camera, camera_transform, &layout) {
        commands.trigger(WorldPress { hex });
    }
}

/// Runs the whole game without a window or GPU and clicks on it with a simulated mouse.
#[cfg(test)]
mod tests {
    use bevy::{
        input::{
            ButtonState,
            keyboard::{Key, KeyboardInput, NativeKey},
            mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel},
            touch::TouchPhase,
        },
        render::{
            RenderPlugin,
            settings::{Backends, RenderCreation, WgpuSettings},
        },
        time::TimeUpdateStrategy,
        ui::UiGlobalTransform,
        window::WindowEvent,
        winit::WinitPlugin,
    };

    use std::time::Duration;

    use super::*;
    use crate::{
        camera::MainCamera,
        construction::placement::{PlacementState, TowerPreview},
        currency::Currency,
        grid::{Grid, hex_dir::HexDir},
        hud::{
            build_menu::{DestroyButton, TowerButton},
            building_menu::BuildingMenu,
            miner_menu::UpgradeButton,
            theme,
        },
        levels::phase::StartPhaseButton,
        logistics::{
            lines::{ConveyorLine, LineFrom, LineState, LineTo},
            production::Recipe,
        },
        state::{InGameState, InteractionMode},
        towers::{conveyor::Conveyor, miner::Miner, stats::TowerStats, tower_type::TowerType},
    };

    struct Game(App);

    impl Game {
        /// A game that just entered `Playing`.
        fn start() -> Self {
            let mut app = App::new();
            app.add_plugins(
                DefaultPlugins
                    .set(RenderPlugin {
                        render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                            backends: None::<Backends>,
                            ..default()
                        })),
                        ..default()
                    })
                    .disable::<WinitPlugin>()
                    .disable::<bevy::log::LogPlugin>()
                    .disable::<bevy::audio::AudioPlugin>(),
            );
            // No audio device is needed, but the game still loads sounds.
            app.init_asset::<AudioSource>();
            app.add_plugins(crate::plugin);
            app.finish();
            app.cleanup();
            let mut game = Self(app);
            game.run(2);
            game.set_state(GameState::Playing);
            game
        }

        fn run(&mut self, frames: usize) {
            for _ in 0..frames {
                self.0.update();
            }
        }

        fn set_state(&mut self, state: GameState) {
            self.0
                .world_mut()
                .resource_mut::<NextState<GameState>>()
                .set(state);
            self.run(3);
        }

        fn click(&mut self, position: Vec2) {
            let world = self.0.world_mut();
            let (window, mut settings) = world
                .query_filtered::<(Entity, &mut Window), With<PrimaryWindow>>()
                .single_mut(world)
                .unwrap();
            settings.set_cursor_position(Some(position));
            world.write_message(WindowEvent::from(CursorMoved {
                window,
                position,
                delta: None,
            }));
            self.run(2);
            for state in [ButtonState::Pressed, ButtonState::Released] {
                self.0
                    .world_mut()
                    .write_message(WindowEvent::from(MouseButtonInput {
                        button: MouseButton::Left,
                        state,
                        window,
                    }));
                self.run(1);
            }
            self.run(1);
        }

        fn hex_position(&mut self, hex: Hex) -> Vec2 {
            let world = self.0.world_mut();
            let ground = world.resource::<HexLayout>().hex_to_world(hex);
            let (camera, transform) = world
                .query_filtered::<(&Camera, &GlobalTransform), With<Camera3d>>()
                .single(world)
                .unwrap();
            camera.world_to_viewport(transform, ground).unwrap()
        }

        fn click_hex(&mut self, hex: Hex) {
            let position = self.hex_position(hex);
            self.click(position);
        }

        fn button(&mut self, tower: TowerType) -> Vec2 {
            let world = self.0.world_mut();
            world
                .query::<(&TowerButton, &UiGlobalTransform)>()
                .iter(world)
                .find(|(button, _)| button.0 == tower)
                .unwrap()
                .1
                .translation
        }

        fn pick(&mut self, tower: TowerType) {
            let position = self.button(tower);
            self.click(position);
        }

        fn click_destroy(&mut self) {
            let world = self.0.world_mut();
            let position = world
                .query_filtered::<&UiGlobalTransform, With<DestroyButton>>()
                .single(world)
                .unwrap()
                .translation;
            self.click(position);
        }

        fn mode(&self) -> InteractionMode {
            *self.0.world().resource::<State<InteractionMode>>().get()
        }

        /// The towers whose button is marked as selected.
        fn marked_buttons(&mut self) -> Vec<TowerType> {
            let marked = BorderColor::all(theme::ACCENT);
            let world = self.0.world_mut();
            world
                .query::<(&TowerButton, &BorderColor)>()
                .iter(world)
                .filter(|(_, border)| **border == marked)
                .map(|(button, _)| button.0)
                .collect()
        }

        fn previews(&mut self) -> usize {
            let world = self.0.world_mut();
            world.query::<&TowerPreview>().iter(world).count()
        }

        fn occupied(&self, hex: Hex) -> bool {
            self.0
                .world()
                .resource::<Grid>()
                .occupant
                .contains_key(&hex)
        }

        fn currency(&self) -> u64 {
            self.0.world().resource::<Currency>().0
        }

        /// The buildings with an open menu.
        fn menus(&mut self) -> Vec<Entity> {
            let world = self.0.world_mut();
            world
                .query::<&BuildingMenu>()
                .iter(world)
                .map(|menu| menu.building)
                .collect()
        }

        fn miner_menus(&mut self) -> usize {
            self.menus()
                .into_iter()
                .filter(|&building| self.0.world().get::<Miner>(building).is_some())
                .count()
        }

        fn shows_text(&mut self, text: &str) -> bool {
            let world = self.0.world_mut();
            world.query::<&Text>().iter(world).any(|it| it.0 == text)
        }

        fn conveyors(&mut self) -> usize {
            let world = self.0.world_mut();
            world.query::<&Conveyor>().iter(world).count()
        }

        fn shift_click_hex(&mut self, hex: Hex) {
            self.key(KeyCode::ShiftLeft, ButtonState::Pressed);
            self.click_hex(hex);
            self.key(KeyCode::ShiftLeft, ButtonState::Released);
        }

        fn key(&mut self, key_code: KeyCode, state: ButtonState) {
            let world = self.0.world_mut();
            let window = world
                .query_filtered::<Entity, With<PrimaryWindow>>()
                .single(world)
                .unwrap();
            world.write_message(KeyboardInput {
                key_code,
                logical_key: Key::Unidentified(NativeKey::Unidentified),
                state,
                text: None,
                repeat: false,
                window,
            });
            self.run(1);
        }

        /// Scrolls the mouse wheel and waits for the camera to settle.
        fn scroll(&mut self, lines: f32) {
            let world = self.0.world_mut();
            let window = world
                .query_filtered::<Entity, With<PrimaryWindow>>()
                .single(world)
                .unwrap();
            world.write_message(MouseWheel {
                unit: MouseScrollUnit::Line,
                x: 0.0,
                y: lines,
                window,
                phase: TouchPhase::Moved,
            });
            self.run(120);
        }

        fn camera(&mut self) -> Transform {
            let world = self.0.world_mut();
            *world
                .query_filtered::<&Transform, With<MainCamera>>()
                .single(world)
                .unwrap()
        }

        /// Builds a turret whose intake faces the miner's output in the west.
        fn build_turret_facing_east(&mut self, hex: Hex) {
            self.pick(TowerType::Turret);
            self.0
                .world_mut()
                .resource_mut::<PlacementState>()
                .active
                .as_mut()
                .unwrap()
                .angle = HexDir(3);
            self.click_hex(hex);
            assert!(self.occupied(hex));
        }

        /// Asserts that one line of `pieces` conveyors runs from the miner into `target`.
        fn assert_miner_feeds(&mut self, target: Hex, pieces: usize) {
            let world = self.0.world_mut();
            let miner = world
                .query_filtered::<Entity, With<Miner>>()
                .single(world)
                .unwrap();
            let target = world.resource::<Grid>().occupant[&target];
            let lines = world
                .query::<(&ConveyorLine, &LineFrom, &LineTo)>()
                .iter(world)
                .map(|(line, from, to)| (line.state, line.pieces.len(), from.0, to.0))
                .collect::<Vec<_>>();
            assert_eq!(lines, [(LineState::Flowing, pieces, miner, target)]);
        }

        fn click_upgrade(&mut self) {
            let world = self.0.world_mut();
            let position = world
                .query_filtered::<&UiGlobalTransform, With<UpgradeButton>>()
                .single(world)
                .unwrap()
                .translation;
            self.click(position);
        }

        /// Level and ore per second.
        fn miner(&mut self) -> (usize, f32) {
            let timestep = self.0.world().resource::<Time<Fixed>>().timestep();
            let world = self.0.world_mut();
            let (miner, recipe) = world.query::<(&Miner, &Recipe)>().single(world).unwrap();
            (miner.level(), recipe.per_second(timestep))
        }
    }

    #[test]
    fn clicks_reach_the_game_through_real_picking() {
        let mut game = Game::start();
        assert_eq!(game.mode(), InteractionMode::Normal);

        // Nothing is built without a picked tower.
        let spot = Hex::new(4, 0);
        game.click_hex(spot);
        assert!(!game.occupied(spot));

        // Pick, then build.
        game.pick(TowerType::Turret);
        assert_eq!(
            (game.mode(), game.previews()),
            (InteractionMode::Placing, 1)
        );
        assert!(!game.occupied(spot));
        let before = game.currency();
        game.click_hex(spot);
        assert!(game.occupied(spot));
        let after = game.currency();
        assert_eq!(after, before - TowerType::Turret.define().price);
        assert_eq!((game.mode(), game.previews()), (InteractionMode::Normal, 0));

        // A blocked spot keeps the placement going and costs nothing.
        game.pick(TowerType::Turret);
        game.click_hex(spot);
        assert_eq!(game.currency(), after);
        assert_eq!(
            (game.mode(), game.previews()),
            (InteractionMode::Placing, 1)
        );

        // Picking another tower swaps the preview, picking it again cancels.
        assert_eq!(game.marked_buttons(), [TowerType::Turret]);
        game.pick(TowerType::Conveyor);
        assert_eq!(game.marked_buttons(), [TowerType::Conveyor]);
        assert_eq!(
            (game.mode(), game.previews()),
            (InteractionMode::Placing, 1)
        );
        game.pick(TowerType::Conveyor);
        assert_eq!((game.mode(), game.previews()), (InteractionMode::Normal, 0));
        assert_eq!(game.marked_buttons(), []);

        // The gap between two buttons is UI: nothing is built behind it.
        game.pick(TowerType::Conveyor);
        let occupied = game.0.world().resource::<Grid>().occupant.len();
        let gap = game
            .button(TowerType::Turret)
            .midpoint(game.button(TowerType::Scrapper));
        game.click(gap);
        assert_eq!(game.0.world().resource::<Grid>().occupant.len(), occupied);
        assert_eq!(game.mode(), InteractionMode::Placing);

        // Next to the "Play" button there is only an invisible row: that is the world.
        let world = game.0.world_mut();
        let play = world
            .query_filtered::<&UiGlobalTransform, With<StartPhaseButton>>()
            .single(world)
            .unwrap()
            .translation;
        // The first click starts a conveyor there, the second builds it.
        game.click(play + Vec2::new(-150.0, 0.0));
        game.click(play + Vec2::new(-150.0, 0.0));
        assert_eq!(
            game.0.world().resource::<Grid>().occupant.len(),
            occupied + 1
        );

        // Leaving the level mid-placement leaves no preview behind.
        game.pick(TowerType::Turret);
        assert_eq!(game.previews(), 1);
        game.set_state(GameState::MainMenu);
        assert_eq!(game.previews(), 0);
    }

    #[test]
    fn the_wheel_zooms_unless_a_building_is_being_placed() {
        let mut game = Game::start();
        game.0
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                16,
            )));
        let start = game.camera();
        let middle = game.hex_position(Hex::ZERO);

        // Up zooms in, down zooms out, and the focus stays in the middle.
        game.scroll(1.0);
        let closer = game.camera();
        assert!(closer.translation.y < start.translation.y);
        assert!(game.hex_position(Hex::ZERO).distance(middle) < 0.1);
        game.scroll(-1.0);
        assert!(game.camera().translation.distance(start.translation) < 1e-3);

        // There is a limit in both directions.
        game.scroll(100.0);
        assert_eq!(game.camera().translation.y, 12.0);
        game.scroll(-100.0);
        assert_eq!(game.camera().translation.y, 60.0);
        assert!(game.hex_position(Hex::ZERO).distance(middle) < 0.1);

        // Destroying does not need the wheel.
        game.click_destroy();
        game.scroll(1.0);
        let before = game.camera();
        assert!(before.translation.y < 60.0);

        // Placing does: it rotates the building, and the camera stays.
        game.pick(TowerType::Turret);
        game.scroll(1.0);
        assert_eq!(game.camera(), before);
        let placement = game.0.world().resource::<PlacementState>();
        assert_eq!(placement.active.as_ref().unwrap().angle, HexDir(1));
    }

    #[test]
    fn the_miner_menu_opens_on_a_click_and_sells_upgrades() {
        let mut game = Game::start();
        game.0.world_mut().resource_mut::<Currency>().0 = 355;
        assert_eq!(game.miner_menus(), 0);

        // Any of the miner's hexes opens its menu, and a second click keeps it open.
        game.click_hex(Hex::new(1, 0));
        assert_eq!(game.miner_menus(), 1);
        game.click_hex(Hex::ZERO);
        assert_eq!(game.miner_menus(), 1);

        assert_eq!(game.miner(), (1, 8.0));
        for (level, rate, left) in [
            (2, 16.0, 305),
            (3, 32.0, 230),
            (4, 64.0, 130),
            (5, 128.0, 5),
        ] {
            game.click_upgrade();
            assert_eq!((game.miner(), game.currency()), ((level, rate), left));
        }

        // Nothing left to buy.
        game.0.world_mut().resource_mut::<Currency>().0 = 1000;
        game.click_upgrade();
        assert_eq!((game.miner(), game.currency()), ((5, 128.0), 1000));

        // A click elsewhere closes it, and so does picking a building.
        game.click_hex(Hex::new(4, 0));
        assert_eq!(game.miner_menus(), 0);
        game.click_hex(Hex::ZERO);
        assert_eq!(game.miner_menus(), 1);
        game.pick(TowerType::Turret);
        assert_eq!(game.miner_menus(), 0);

        // While placing, the miner is just a blocked spot.
        game.click_hex(Hex::ZERO);
        assert_eq!(game.miner_menus(), 0);
        assert_eq!(game.mode(), InteractionMode::Placing);
    }

    #[test]
    fn the_tower_menu_shows_the_stats_of_the_clicked_tower() {
        let mut game = Game::start();
        game.0.world_mut().resource_mut::<Currency>().0 = 1000;
        let spots = [
            (TowerType::Turret, Hex::new(4, 0)),
            (TowerType::Mortar, Hex::new(-4, 0)),
            (TowerType::LightBulletFactory, Hex::new(0, 4)),
        ];
        let [turret, mortar, _] = spots.map(|(tower, hex)| {
            game.pick(tower);
            game.click_hex(hex);
            game.0.world().resource::<Grid>().occupant[&hex]
        });
        assert_eq!(game.menus(), [], "building something doesn't open its menu");

        for (tower, shots, damage) in [(turret, 1234, 5678.4), (mortar, 7, 900.0)] {
            let mut stats = game.0.world_mut().get_mut::<TowerStats>(tower).unwrap();
            stats.shots = shots;
            stats.damage = damage;
        }

        game.click_hex(spots[0].1);
        assert_eq!(game.menus(), [turret]);
        assert!(game.shows_text("Turret"));
        assert!(game.shows_text("1,234") && game.shows_text("5,678"));

        // It keeps counting while it is open.
        let mut stats = game.0.world_mut().get_mut::<TowerStats>(turret).unwrap();
        stats.shots += 1;
        game.run(1);
        assert!(game.shows_text("1,235"));

        // There is only one menu, whatever kind of building it is for.
        game.click_hex(spots[1].1);
        assert_eq!(game.menus(), [mortar]);
        assert!(game.shows_text("Mortar") && game.shows_text("900"));
        assert!(!game.shows_text("1,235"));
        game.click_hex(Hex::ZERO);
        assert_eq!((game.menus().len(), game.miner_menus()), (1, 1));
        game.click_hex(spots[0].1);
        assert_eq!(game.menus(), [turret]);

        // A factory has nothing to show.
        game.click_hex(spots[2].1);
        assert_eq!(game.menus(), []);

        game.click_hex(spots[0].1);
        game.click_destroy();
        assert_eq!(game.menus(), []);
    }

    #[test]
    fn an_upgrade_the_player_cannot_pay_for_does_nothing() {
        let mut game = Game::start();
        game.0.world_mut().resource_mut::<Currency>().0 = 49;
        game.click_hex(Hex::ZERO);
        game.click_upgrade();
        assert_eq!((game.miner(), game.currency()), ((1, 8.0), 49));
    }

    #[test]
    fn a_conveyor_grows_from_its_start_into_a_route() {
        let mut game = Game::start();
        let target = Hex::new(-5, 0);
        game.build_turret_facing_east(target);
        let before = game.currency();

        // The first click only starts the route.
        game.pick(TowerType::Conveyor);
        game.click_hex(Hex::new(-2, 0));
        assert_eq!(game.mode(), InteractionMode::Placing);
        assert_eq!((game.conveyors(), game.currency()), (0, before));

        // The second one builds it, connected to the ports on both sides.
        game.click_hex(Hex::new(-4, 0));
        assert_eq!((game.mode(), game.previews()), (InteractionMode::Normal, 0));
        assert_eq!((game.conveyors(), game.currency()), (3, before - 3));
        game.assert_miner_feeds(target, 3);
    }

    #[test]
    fn a_route_runs_from_building_to_building_through_pinned_corners() {
        let mut game = Game::start();
        let target = Hex::new(-5, 0);
        game.build_turret_facing_east(target);

        let corner = Hex::new(-4, 2);
        game.pick(TowerType::Conveyor);
        game.click_hex(Hex::ZERO);
        game.shift_click_hex(corner);
        assert_eq!(game.conveyors(), 0);
        game.click_hex(target);

        assert!(game.occupied(corner));
        let pieces = game.conveyors();
        assert!(pieces > 3);
        game.assert_miner_feeds(target, pieces);
    }

    #[test]
    fn a_loose_belt_is_extended_into_an_input_and_never_an_output() {
        let mut game = Game::start();
        game.pick(TowerType::Conveyor);
        game.click_hex(Hex::ZERO);
        game.click_hex(Hex::new(-3, 0));
        assert_eq!(game.conveyors(), 2);

        // Not rotated, the factory's output on its east side is the closer port.
        let factory = Hex::new(-8, 0);
        game.pick(TowerType::LightBulletFactory);
        game.click_hex(factory);
        game.pick(TowerType::Conveyor);
        game.click_hex(Hex::new(-3, 0));
        game.click_hex(factory);

        let pieces = game.conveyors();
        game.assert_miner_feeds(factory, pieces);
    }

    #[test]
    fn escape_drops_a_started_route_and_one_too_expensive_is_not_built() {
        let mut game = Game::start();
        game.0.world_mut().resource_mut::<Currency>().0 = 2;
        game.pick(TowerType::Conveyor);
        game.click_hex(Hex::new(-2, 0));
        game.click_hex(Hex::new(-4, 0));
        assert_eq!(game.mode(), InteractionMode::Placing);
        assert_eq!((game.conveyors(), game.currency()), (0, 2));

        // The conveyor stays picked and the game keeps running.
        game.key(KeyCode::Escape, ButtonState::Pressed);
        game.key(KeyCode::Escape, ButtonState::Released);
        let world = game.0.world();
        assert_eq!(
            world.resource::<State<InGameState>>().get(),
            &InGameState::Running
        );
        let active = world.resource::<PlacementState>().active.as_ref().unwrap();
        assert!(active.route.is_empty());

        // Two clicks on one hex build a single conveyor.
        let spot = Hex::new(4, 0);
        game.click_hex(spot);
        game.click_hex(spot);
        assert!(game.occupied(spot));
        assert_eq!((game.conveyors(), game.currency()), (1, 1));
    }

    #[test]
    fn destroying_stays_active_and_spares_the_miner() {
        let mut game = Game::start();
        let turret = Hex::new(-5, 0);
        game.build_turret_facing_east(turret);
        game.pick(TowerType::Conveyor);
        game.click_hex(Hex::ZERO);
        game.click_hex(turret);
        game.assert_miner_feeds(turret, 3);
        let factory = Hex::new(4, 0);
        game.pick(TowerType::LightBulletFactory);
        game.click_hex(factory);

        // Entering closes the miner's menu and drops a building that was being placed.
        game.click_hex(Hex::ZERO);
        assert_eq!(game.miner_menus(), 1);
        game.click_destroy();
        assert_eq!(game.miner_menus(), 0);
        game.pick(TowerType::Turret);
        game.click_destroy();
        assert_eq!(
            (game.mode(), game.previews()),
            (InteractionMode::Destroying, 0)
        );
        let before = game.currency();

        // Neither the miner nor empty ground reacts, or ends the mode.
        game.click_hex(Hex::ZERO);
        game.click_hex(Hex::new(0, 4));
        assert!(game.occupied(Hex::ZERO));
        assert_eq!(game.miner_menus(), 0);

        // Any hex of a building removes all of it, one building after the other.
        game.click_hex(factory + Hex::new(1, 0));
        assert!(!game.occupied(factory) && !game.occupied(factory + Hex::new(1, 0)));
        game.click_hex(Hex::new(-3, 0));
        assert_eq!((game.conveyors(), game.occupied(turret)), (2, true));
        assert_eq!(game.mode(), InteractionMode::Destroying);
        assert_eq!(game.currency(), before);

        // The cut belt no longer reaches the turret.
        let world = game.0.world_mut();
        assert_eq!(world.query::<&LineTo>().iter(world).count(), 0);
        assert_eq!(world.query::<&ConveyorLine>().iter(world).count(), 2);

        // Escape leaves the mode without pausing, and the freed hexes can be built on.
        game.key(KeyCode::Escape, ButtonState::Pressed);
        game.key(KeyCode::Escape, ButtonState::Released);
        assert_eq!(game.mode(), InteractionMode::Normal);
        let state = game.0.world().resource::<State<InGameState>>();
        assert_eq!(state.get(), &InGameState::Running);
        game.pick(TowerType::Conveyor);
        game.click_hex(Hex::new(-3, 0));
        game.click_hex(Hex::new(-3, 0));
        game.assert_miner_feeds(turret, 3);

        // The button toggles.
        game.click_destroy();
        game.click_destroy();
        assert_eq!(game.mode(), InteractionMode::Normal);
    }
}
