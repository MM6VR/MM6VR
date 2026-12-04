//! Screen runtime: renders .ron screen definitions as composable Bevy UI layers.
//!
//! Multiple screens can be visible simultaneously (e.g. HUD + building UI).
//! - `LoadScreen("x")` — replaces ALL screens with a single new one
//! - `ShowScreen("x")` — adds a screen layer on top of existing ones
//! - `HideScreen("x")` — removes a specific screen layer

use std::collections::HashMap;
use bevy_xr_utils::actions::{
    ActionType,
    ActiveSet,
    XRUtilsAction,
    XRUtilsActionSet,
    XRUtilsActionState,
    XRUtilsActionSystems,
    XRUtilsActionsPlugin,
    XRUtilsBinding,
};
use bevy::ecs::message::Message;
use bevy::prelude::*;
use bevy_xr_utils::tracking_utils::{XrTrackedRightGrip, XrTrackedView};
use bevy_mod_openxr::openxr_session_available;
use openmm_data::assets::SmkDecoder;

use super::Screen;
use crate::GameState;

pub struct ScreenRuntimePlugin;

impl Plugin for ScreenRuntimePlugin {
    fn build(&self, app: &mut App) {
        use super::elements::{dynamic_texture_update, text_update, update_screen_crosshair};
        use super::interaction::{
            click_flash_tick, hover_actions, hover_animate_tick, pixel_perfect_focus, process_pending_actions,
            screen_click, screen_hover, screen_keys, text_hover,
        };
        use super::setup::{
            ensure_vr_menu_camera, game_screen_setup, loading_screen_setup,
            menu_intro_setup, menu_screen_setup, screen_teardown,
        };
        use super::video::{
            reset_vr_video_anchor, spawn_vr_menu_plane, spawn_vr_video_planes, sync_vr_video_planes, video_tick,
            VrVideoAnchor,
        };

        let screen_states = in_state(GameState::Menu)
            .or(in_state(GameState::Game))
            .or(in_state(GameState::Loading));

            app.add_plugins(super::bindings::BindingsPlugin)
            .add_plugins(XRUtilsActionsPlugin)
            .add_message::<ScreenActions>()
            .add_message::<ScreenActionEvent>()
            .init_resource::<VrVideoAnchor>()
            .init_resource::<ScreenLayers>()
            .init_resource::<ScreenUiHovered>()
            .init_resource::<crate::game::save::slots::SaveManager>()
            .init_resource::<crate::screens::PropertyRegistry>()
            // Menu state: load "menu" screen.
            .add_systems(OnEnter(GameState::Menu), menu_screen_setup)
            .add_systems(OnExit(GameState::Menu), (screen_teardown, reset_vr_video_anchor).chain())
            // Loading state: load "loading" screen.
            .add_systems(OnEnter(GameState::Loading), loading_screen_setup)
            .add_systems(OnExit(GameState::Loading), screen_teardown)
            // Game state: load "ingame" screen as HUD overlay (no extra camera).
            .add_systems(OnEnter(GameState::Game), game_screen_setup)
            .add_systems(OnExit(GameState::Game), screen_teardown)
                        // Create the tracked VR menu camera once OpenXR is available.
            .add_systems(
                Update,
                (ensure_vr_menu_camera, menu_intro_setup)
                    .chain()
                    .run_if(in_state(GameState::Menu))
                    .run_if(openxr_session_available),
            )
            // Interaction and text systems run in Menu, Loading, and Game states.
            .add_systems(Update, pixel_perfect_focus.run_if(screen_states.clone()))
            .add_systems(Update, screen_hover.run_if(screen_states.clone()))
            .add_systems(Update, hover_actions.run_if(screen_states.clone()))
            .add_systems(Update, hover_animate_tick.run_if(screen_states.clone()))
            .add_systems(Update, screen_click.after(screen_hover).run_if(screen_states.clone()))
            .add_systems(Update, screen_keys.run_if(screen_states.clone()))
            .add_systems(
                Update,
                (video_tick, spawn_vr_menu_plane, spawn_vr_video_planes, sync_vr_video_planes)
                    .chain()
                    .run_if(screen_states.clone()),
            )
            .add_systems(
                Update,
                crate::game::ui::party_creation::update_party_creation_registry.run_if(screen_states.clone()),
            )
            .add_systems(
                Update,
                crate::game::ui::party_creation::sync_creation_arrows.run_if(screen_states.clone()),
            )
            .add_systems(Update, text_update.run_if(screen_states.clone()))
            .add_systems(Update, dynamic_texture_update.run_if(screen_states.clone()))
            .add_systems(
                Update,
                crate::game::save::slots::update_save_registry.run_if(screen_states.clone()),
            )
            .add_systems(Update, click_flash_tick.run_if(screen_states.clone()))
            .add_systems(Update, process_pending_actions.run_if(screen_states.clone()))
            .add_systems(
                Update,
                crate::game::ui::party_creation::handle_creation_actions
                    .run_if(screen_states.clone())
                    .run_if(resource_exists::<crate::game::ui::party_creation::PartyCreationState>),
            )
            .add_systems(Update, update_screen_crosshair.run_if(screen_states.clone()))
            .add_systems(Update, text_hover.run_if(screen_states));
            app.add_systems(
                Startup,
                create_vr_menu_trigger.before(XRUtilsActionSystems::CreateEvents),
            );
            
            app.add_systems(Update, detect_vr_menu_trigger);
            app.init_resource::<VrMenuPointerState>();
            app.init_resource::<VrHudPointerState>();
            app.init_resource::<VrHudPointerActive>();
            app.add_systems(
                Update,
                vr_menu_pointer.before(screen_hover).run_if(in_state(GameState::Menu)),
            );
            app.add_systems(
                Update,
                vr_hud_pointer.before(screen_hover).run_if(in_state(GameState::Game)),
            );
    }
}
#[derive(Component)]
pub(super) struct VrMenuTriggerAction;

fn create_vr_menu_trigger(mut commands: Commands) {
    let set = commands.spawn((
        XRUtilsActionSet {
            name: "mm6_vr_menu".into(),
            pretty_name: "MM6 VR Menu".into(),
            priority: 0,
        },
        ActiveSet,
    )).id();

    let action = commands.spawn((
        XRUtilsAction {
            action_name: "menu_select".into(),
            localized_name: "Menu Select".into(),
            action_type: ActionType::Bool,
        },
        VrMenuTriggerAction,
    )).id();

    let binding = commands.spawn(XRUtilsBinding {
        profile: "/interaction_profiles/valve/index_controller".into(),
        binding: "/user/hand/right/input/trigger/click".into(),
    }).id();

    commands.entity(action).add_child(binding);
    commands.entity(set).add_child(action);
}

fn detect_vr_menu_trigger(
    actions: Query<&XRUtilsActionState, With<VrMenuTriggerAction>>,
) {
    for state in &actions {
        if let XRUtilsActionState::Bool(state) = state {
            if state.current_state && state.changed_since_last_sync {
                info!("MM6 VR menu: right trigger pressed");
            }
        }
    }
}

// VR right-controller pointer for the world-space menu.
#[derive(Resource, Default)]
struct VrMenuPointerState {
    hovered: Option<Entity>,
}

fn vr_menu_pointer(
    controllers: Query<&GlobalTransform, With<XrTrackedRightGrip>>,
    planes: Query<&GlobalTransform, With<super::video::VrMenuPlaneSpawned>>,
    actions: Query<&XRUtilsActionState, With<VrMenuTriggerAction>>,
    buttons: Query<
        (Entity, &ComputedNode, &bevy::ui::UiGlobalTransform, Option<&ElementAlphaMask>, &RuntimeElement),
        (With<Button>, With<RuntimeElement>),
    >,
    layers: Res<ScreenLayers>,
    mut interactions: Query<&mut Interaction>,
    mut pointer: ResMut<VrMenuPointerState>,
) {
    let clear_previous = |entity: Entity, interactions: &mut Query<&mut Interaction>| {
        if let Ok(mut interaction) = interactions.get_mut(entity) {
            *interaction = Interaction::None;
        }
    };

    let (Ok(controller), Ok(plane)) = (controllers.single(), planes.single()) else {
        if let Some(previous) = pointer.hovered.take() {
            clear_previous(previous, &mut interactions);
        }
        return;
    };

    let origin = controller.translation();
    let direction = controller.rotation()
        * (Quat::from_rotation_x(-std::f32::consts::FRAC_PI_4) * Vec3::NEG_Z);

    let plane_normal = plane.rotation() * Vec3::Z;
    let denominator = plane_normal.dot(direction);

    if denominator.abs() < 0.0001 {
        if let Some(previous) = pointer.hovered.take() {
            clear_previous(previous, &mut interactions);
        }
        return;
    }

    let distance = plane_normal.dot(plane.translation() - origin) / denominator;

    if distance <= 0.0 {
        if let Some(previous) = pointer.hovered.take() {
            clear_previous(previous, &mut interactions);
        }
        return;
    }

    let world_hit = origin + direction * distance;
    let local_hit = plane.to_matrix().inverse().transform_point3(world_hit);

    if local_hit.x.abs() > 1.0 || local_hit.y.abs() > 0.75 {
        if let Some(previous) = pointer.hovered.take() {
            clear_previous(previous, &mut interactions);
        }
        return;
    }

    let cursor = Vec2::new(
        (local_hit.x + 1.0) * 320.0,
        (0.75 - local_hit.y) * 320.0,
    );

    let Some(top_screen) = layers.order.last() else {
        if let Some(previous) = pointer.hovered.take() {
            clear_previous(previous, &mut interactions);
        }
        return;
    };

    let target = buttons
        .iter()
        .filter_map(|(entity, node, transform, mask, runtime_element)| {
            if &runtime_element.screen_id != top_screen
                || !node.contains_point(*transform, cursor)
            {
                return None;
            }

            let normalized = node.normalize_point(*transform, cursor)?;
            let uv = normalized + Vec2::splat(0.5);

            if mask.is_some_and(|mask| !mask.0.test(uv.x, uv.y)) {
                return None;
            }

            Some((entity, node.stack_index))
        })
        .max_by_key(|(_, stack_index)| *stack_index)
        .map(|(entity, _)| entity);

    let trigger_pressed = actions.iter().any(|state| {
        matches!(
            state,
            XRUtilsActionState::Bool(state)
                if state.current_state && state.changed_since_last_sync
        )
    });

    if pointer.hovered != target {
        if let Some(previous) = pointer.hovered {
            clear_previous(previous, &mut interactions);
        }
        pointer.hovered = target;
    }

    if let Some(entity) = target {
        if let Ok(mut interaction) = interactions.get_mut(entity) {
            let desired = if trigger_pressed {
                Interaction::Pressed
            } else {
                Interaction::Hovered
            };
            if *interaction != desired {
                *interaction = desired;
            }
        }
    }
}
// ── Components & resources ──────────────────────────────────────────────────


// VR HUD pointer state. Kept separate from the world-space menu pointer.
#[derive(Resource, Default)]
struct VrHudPointerState {
    hovered: Option<Entity>,
}

// True while the gameplay VR pointer has valid tracked devices.
#[derive(Resource, Default)]
pub(crate) struct VrHudPointerActive(pub(crate) bool);

// Right-controller pointer for the screen-space in-game HUD.
fn vr_hud_pointer(
    controllers: Query<&GlobalTransform, With<XrTrackedRightGrip>>,
    cameras: Query<&GlobalTransform, With<XrTrackedView>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    actions: Query<&XRUtilsActionState, With<VrMenuTriggerAction>>,
    buttons: Query<
        (Entity, &ComputedNode, &bevy::ui::UiGlobalTransform, Option<&ElementAlphaMask>, &RuntimeElement),
        (With<Button>, With<RuntimeElement>),
    >,
    layers: Res<ScreenLayers>,
    mut interactions: Query<&mut Interaction>,
    mut pointer: ResMut<VrHudPointerState>,
    mut pointer_active: ResMut<VrHudPointerActive>,
) {
    let clear_previous = |entity: Entity, interactions: &mut Query<&mut Interaction>| {
        if let Ok(mut interaction) = interactions.get_mut(entity) {
            *interaction = Interaction::None;
        }
    };

    pointer_active.0 = false;

    let (Ok(controller), Ok(camera), Ok(window)) =
        (controllers.single(), cameras.single(), windows.single())
    else {
        if let Some(previous) = pointer.hovered.take() {
            clear_previous(previous, &mut interactions);
        }
        return;
    };

    let window_width = window.width();
    let window_height = window.height();

    if window_width <= 0.0 || window_height <= 0.0 {
        if let Some(previous) = pointer.hovered.take() {
            clear_previous(previous, &mut interactions);
        }
        return;
    }

    pointer_active.0 = true;

    // Virtual HUD plane follows the headset and sits two metres ahead.
    let camera_rotation = camera.rotation();
    let plane_center = camera.translation() + camera_rotation * (Vec3::NEG_Z * 2.0);
    let plane_normal = camera_rotation * Vec3::Z;

    // Match the existing VR menu pointer's controller-ray angle.
    let origin = controller.translation();
    let direction = controller.rotation()
        * (Quat::from_rotation_x(-std::f32::consts::FRAC_PI_4) * Vec3::NEG_Z);

    let denominator = plane_normal.dot(direction);

    if denominator.abs() < 0.0001 {
        if let Some(previous) = pointer.hovered.take() {
            clear_previous(previous, &mut interactions);
        }
        return;
    }

    let distance = plane_normal.dot(plane_center - origin) / denominator;

    if distance <= 0.0 {
        if let Some(previous) = pointer.hovered.take() {
            clear_previous(previous, &mut interactions);
        }
        return;
    }

    let world_hit = origin + direction * distance;
    let local_hit = camera_rotation.inverse() * (world_hit - plane_center);
    let aspect = window_width / window_height;

    if local_hit.x.abs() > aspect || local_hit.y.abs() > 1.0 {
        if let Some(previous) = pointer.hovered.take() {
            clear_previous(previous, &mut interactions);
        }
        return;
    }

    // Convert the plane hit into logical HUD screen coordinates.
    let cursor = Vec2::new(
        (local_hit.x / aspect + 1.0) * 0.5 * window_width,
        (1.0 - local_hit.y) * 0.5 * window_height,
    );

    let Some(top_screen) = layers.order.last() else {
        if let Some(previous) = pointer.hovered.take() {
            clear_previous(previous, &mut interactions);
        }
        return;
    };

    // Find the topmost eligible button under the controller pointer.
    let target = buttons
        .iter()
        .filter_map(|(entity, node, transform, mask, runtime_element)| {
            if &runtime_element.screen_id != top_screen
                || !node.contains_point(*transform, cursor)
            {
                return None;
            }

            let normalized = node.normalize_point(*transform, cursor)?;
            let uv = normalized + Vec2::splat(0.5);

            if mask.is_some_and(|mask| !mask.0.test(uv.x, uv.y)) {
                return None;
            }

            Some((entity, node.stack_index))
        })
        .max_by_key(|(_, stack_index)| *stack_index)
        .map(|(entity, _)| entity);

    let trigger_pressed = actions.iter().any(|state| {
        matches!(
            state,
            XRUtilsActionState::Bool(state)
                if state.current_state && state.changed_since_last_sync
        )
    });

    if pointer.hovered != target {
        if let Some(previous) = pointer.hovered {
            clear_previous(previous, &mut interactions);
        }
        pointer.hovered = target;
    }

    if let Some(entity) = target {
        if let Ok(mut interaction) = interactions.get_mut(entity) {
            let desired = if trigger_pressed {
                Interaction::Pressed
            } else {
                Interaction::Hovered
            };

            if *interaction != desired {
                *interaction = desired;
            }
        }
    }
}
/// Marks the screen-system crosshair entity.
#[derive(Component)]
pub(super) struct ScreenCrosshair;

/// Tags an entity as belonging to a specific screen layer.
#[derive(Component, Clone)]
pub(crate) struct ScreenLayer(pub(crate) String);

/// Maps a Bevy entity to a screen element index within its layer.
#[derive(Component)]
pub(crate) struct RuntimeElement {
    pub(crate) screen_id: String,
    pub(crate) index: usize,
    /// The RON element `id` field — for ShowSprite/HideSprite lookup.
    pub(crate) element_id: String,
}

#[derive(Component)]
pub(super) struct HoverOverlay;

#[derive(Component)]
pub(super) struct ScreenMusic(pub(super) String);

/// CPU-side alpha mask for pixel-perfect hit testing on a UI image.
#[derive(Component)]
pub(crate) struct ElementAlphaMask(pub(crate) std::sync::Arc<crate::game::sprites::loading::AlphaMask>);

#[derive(Component)]
pub(crate) struct ClickFlash {
    pub(crate) timer: Timer,
    pub(crate) pending_actions: Vec<String>,
}

/// Pre-loaded "clicked" state texture + the default texture handle for restoration.
#[derive(Component)]
pub(crate) struct ClickedTexture {
    pub(crate) clicked: Handle<Image>,
    /// None when element has no default texture (restore to hidden).
    pub(crate) default: Option<Handle<Image>>,
}

#[derive(Component)]
pub(crate) struct HoverTexture {
    pub(crate) hover: Handle<Image>,
    pub(crate) default: Option<Handle<Image>>,
}

/// Pre-loaded "hover" state animation.
#[derive(Component)]
pub(crate) struct HoverAnimation {
    pub(crate) handles: Vec<Handle<Image>>,
    pub(crate) default: Option<Handle<Image>>,
    pub(crate) fps: f32,
    pub(crate) elapsed: f32,
    pub(crate) current_frame: usize,
    pub(crate) ping_pong: bool,
}

/// Pre-loaded "clicked" state animation.
#[derive(Component)]
pub(crate) struct ClickedAnimation {
    pub(crate) handles: Vec<Handle<Image>>,
    pub(crate) default: Option<Handle<Image>>,
    pub(crate) fps: f32,
    pub(crate) elapsed: f32,
    pub(crate) current_frame: usize,
}

/// Frame animation — cycles through numbered textures at a given FPS.
#[derive(Component)]
pub(crate) struct FrameAnimation {
    pub(crate) handles: Vec<Handle<Image>>,
    pub(crate) fps: f32,
    pub(crate) elapsed: f32,
    pub(crate) current_frame: usize,
}

/// Marks a text element with its data source binding.
#[derive(Component)]
pub(super) struct RuntimeText {
    pub(super) source: String,
    pub(super) value: String,
    pub(super) color_expr: String,
    pub(super) font: String,
    pub(super) font_size: f32,
    pub(super) color: [u8; 4],
    pub(super) base_color: [u8; 4],
    pub(super) hover_color: Option<[u8; 4]>,
    pub(super) align: String,
    /// Bounding box in reference pixels: (x, y, w, h).
    pub(super) bounds: (f32, f32, f32, f32),
    /// Last rendered text — skip re-render if unchanged.
    pub(super) last_text: String,
    /// Last rendered color — skip re-render if unchanged.
    pub(super) last_color: [u8; 4],
    /// Cached text width in font pixels — avoids per-frame `measure()` calls.
    pub(super) cached_measure_px: f32,
}

/// Element starts hidden (from `hidden: true` in RON). Restored to Hidden on unhover.
#[derive(Component)]
pub(super) struct HiddenByDefault;

/// Runtime state for an inline SMK video.
#[derive(Component)]
pub(super) struct InlineVideo {
    pub(super) decoder: SmkDecoder,
    pub(super) image_handle: Handle<Image>,
    pub(super) frame_timer: f32,
    pub(super) spf: f32,
    pub(super) looping: bool,
    pub(super) skippable: bool,
    pub(super) on_end: Vec<String>,
    pub(super) smk_bytes: Vec<u8>,
    pub(super) finished: bool,
    pub(super) life_timer: f32,
}

/// All active screen layers, keyed by screen id.
#[derive(Resource, Default)]
pub struct ScreenLayers {
    pub screens: HashMap<String, Screen>,
    /// Insertion order of visible screens; last item is topmost.
    pub order: Vec<String>,
}

impl ScreenLayers {
    pub fn has_modal(&self) -> bool {
        self.screens.values().any(|s| s.kind == super::ScreenKind::Modal)
    }

    /// Return the topmost visible modal screen id.
    pub fn top_modal_id(&self) -> Option<&str> {
        self.order.iter().rev().find_map(|id| {
            self.screens
                .get(id)
                .and_then(|screen| (screen.kind == super::ScreenKind::Modal).then_some(id.as_str()))
        })
    }
}

/// Queued actions from click handlers, processed next frame.
#[derive(Message, Clone)]
pub(crate) struct ScreenActions {
    pub(crate) actions: Vec<String>,
}

/// Forwarded action that no universal handler recognized.
/// Screen-specific systems consume these to handle their own actions.
#[derive(Message, Clone)]
pub struct ScreenActionEvent(pub String);

/// Tracks whether a screen UI element is currently hovered.
/// When true, the world interaction system skips footer clearing.
#[derive(Resource, Default)]
pub struct ScreenUiHovered(pub bool);


