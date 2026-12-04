use bevy::log::LogPlugin;
use bevy::prelude::*;
use bevy::window::{PresentMode, Window, WindowMode, WindowResolution};
use bevy_framepace::{FramepacePlugin, FramepaceSettings, FrametimeLimit, Limiter};
use bevy_mod_openxr::add_xr_plugins;
use bevy_mod_xr::session::XrTrackingRoot;
use bevy_mod_openxr::poll_events::{OxrEventHandlerExt, OxrEventIn};
use openxr::{Event as OxrEvent, SessionState};
use bevy_xr_utils::tracking_utils::TrackingUtilitiesPlugin;
use std::time::Duration;
use bevy_mod_openxr::action_binding::{OxrSendActionBindings, OxrSuggestActionBinding};
use bevy_xr_utils::tracking_utils::{
    ControllerActions,
    XrTrackedLeftGrip,
    XrTrackedRightGrip,
};

use crate::APP_NAME;
use crate::system::config::GameConfig;
use crate::system::log::{log_level, log_level_name};

#[derive(Resource, Default)]
pub(crate) struct XrHeadsetFocus(pub(crate) bool);

fn update_xr_headset_focus(
    event: OxrEventIn,
    mut focus: ResMut<XrHeadsetFocus>,
) {
    if let OxrEvent::SessionStateChanged(state) = *event {
        focus.0 = state.state() == SessionState::FOCUSED;
        info!("XR headset focus: {}", if focus.0 { "focused" } else { "unfocused" });
    }
}

pub(crate) fn xr_headset_unfocused(
    focus: Option<Res<XrHeadsetFocus>>,
) -> bool {
    !focus.is_some_and(|focus| focus.0)
}
/// Converts an `fps_cap` config value into the framepace limiter strategy.
/// 0 disables limiting entirely.
fn limiter_from_cap(fps_cap: u32) -> Limiter {
    if fps_cap == 0 {
        Limiter::Off
    } else {
        Limiter::Manual(Duration::from_secs_f64(1.0 / fps_cap as f64))
    }
}

/// Syncs `FramepaceSettings` when `GameConfig::fps_cap` is mutated at runtime
/// (e.g. from the developer console). Tracks the previous cap so unrelated
/// config changes (volume, vsync, …) don't touch the framepace resource and
/// trigger downstream change-detection on its proxy.
fn sync_framepace_settings(
    cfg: Res<GameConfig>,
    mut settings: ResMut<FramepaceSettings>,
    limit: Res<FrametimeLimit>,
    mut last_cap: Local<Option<u32>>,
    mut log_timer: Local<f32>,
    time: Res<Time>,
) {
    // Log framepace diagnostics periodically.
    *log_timer -= time.delta_secs();
    if *log_timer <= 0.0 {
        *log_timer = 10.0;
        let current_limit = limit.0.try_lock().map(|l| format!("{l:?}")).unwrap_or("locked".into());
        let fps = 1.0 / time.delta_secs().max(0.0001);
        debug!(
            "Framepace: limiter={}, limit={current_limit}, actual_fps={fps:.0}",
            settings.limiter
        );
    }

    if *last_cap == Some(cfg.fps_cap) {
        return;
    }
    *last_cap = Some(cfg.fps_cap);
    let limiter = limiter_from_cap(cfg.fps_cap);
    info!("Framepace limiter set: {limiter} (fps_cap={})", cfg.fps_cap);
    settings.limiter = limiter;
}

pub struct EngineConfigPlugin;

impl Plugin for EngineConfigPlugin {
    fn build(&self, app: &mut App) {
        let cfg = app.world().resource::<GameConfig>().clone();

        // Present mode is purely controlled by the vsync setting. The
        // `fps_cap` is enforced independently by `bevy_framepace` so it works
        // regardless of vsync mode (otherwise vsync=off + fps_cap=60 would
        // silently spin the CPU at thousands of fps).
        let present_mode = match cfg.vsync.as_str() {
            "fast" => PresentMode::Mailbox,
            "off" => PresentMode::Immediate,
            _ => PresentMode::AutoVsync,
        };

        let window_mode = match cfg.window_mode.as_str() {
            "borderless" => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            "fullscreen" => {
                WindowMode::Fullscreen(MonitorSelection::Current, bevy::window::VideoModeSelection::Current)
            }
            _ => WindowMode::Windowed,
        };

        let resolution = WindowResolution::new(cfg.width, cfg.height);

        // Build tracing filter: external crates → warn, our crates → configured level.
        // Format: "warn,openmm=info,lod=info"
        let level = log_level(&cfg);
        let level_str = log_level_name(level);
        let log_filter = format!(
            "warn,openmm={level_str},lod={level_str},bevy_mod_openxr=info,bevy_mod_xr=info,bevy_xr_utils=info,openxr=info"
        );

        let plugins = DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: APP_NAME.into(),
                    present_mode,
                    mode: window_mode,
                    resolution,
                    resize_constraints: bevy::window::WindowResizeConstraints {
                        min_width: 640.0,
                        min_height: 480.0,
                        ..default()
                    },
                    prevent_default_event_handling: false,
                    ..default()
                }),
                ..default()
            })
            .set(LogPlugin {
                filter: log_filter,
                level,
                ..default()
            });

        let initial_framepace = FramepaceSettings {
            limiter: limiter_from_cap(cfg.fps_cap),
        };

        app.init_resource::<XrHeadsetFocus>()
        .add_plugins(add_xr_plugins(plugins))
        .add_plugins(TrackingUtilitiesPlugin)
        .add_plugins(FramepacePlugin)
        .insert_resource(initial_framepace)
        .add_systems(
            OxrSendActionBindings,
            suggest_valve_index_grip_bindings,
        )
        .add_systems(Startup, spawn_vr_lasers)
        .add_systems(Update, attach_controller_visuals_to_tracking_root)
        .add_oxr_event_handler(update_xr_headset_focus);

        // Pre-populate the FrametimeLimit so the render-thread limiter is active
        // from the very first frame. Without this, the limit stays at 0ns until
        // `get_display_refresh_rate` runs, causing an initial burst of uncapped
        // frames that spike CPU.
        if let Some(limit_res) = app.world().get_resource::<FrametimeLimit>()
            && let Ok(mut limit) = limit_res.0.try_lock()
        {
            *limit = Duration::from_secs_f64(1.0 / cfg.fps_cap.max(1) as f64);
            info!("Framepace: pre-set limit to {:?} (fps_cap={})", *limit, cfg.fps_cap);
        }

        app.add_systems(Update, sync_framepace_settings);
    }
}

/// Returns the MSAA component to add to the 3D camera based on config.
pub fn camera_msaa(cfg: &GameConfig) -> Msaa {
    let wants_msaa = matches!(cfg.antialiasing.as_str(), "msaa2" | "msaa4" | "msaa8");

    let needs_msaa_off = cfg.ssao || cfg.bloom;
    if needs_msaa_off && wants_msaa {
        warn!(
            "Post-processing (bloom/SSAO/DOF) requires Msaa::Off — disabling MSAA (antialiasing='{}' ignored)",
            cfg.antialiasing
        );
        return Msaa::Off;
    }
    if needs_msaa_off && !matches!(cfg.antialiasing.as_str(), "fxaa" | "smaa" | "taa" | "off") {
        warn!("Post-processing requires Msaa::Off — forcing Msaa::Off (set antialiasing to fxaa/smaa/taa)");
        return Msaa::Off;
    }

    match cfg.antialiasing.as_str() {
        "msaa2" => Msaa::Sample2,
        "msaa4" => Msaa::Sample4,
        "msaa8" => Msaa::Sample8,
        "off" => Msaa::Off,
        "fxaa" | "smaa" | "taa" => Msaa::Off,
        _ => Msaa::Sample4,
    }
}

/// Returns an optional FXAA component for the 3D camera.
pub fn camera_fxaa(cfg: &GameConfig) -> Option<bevy::anti_alias::fxaa::Fxaa> {
    if cfg.antialiasing == "fxaa" {
        Some(bevy::anti_alias::fxaa::Fxaa::default())
    } else {
        None
    }
}

/// Returns an optional SMAA component for the 3D camera.
pub fn camera_smaa(cfg: &GameConfig) -> Option<bevy::anti_alias::smaa::Smaa> {
    if cfg.antialiasing == "smaa" {
        Some(bevy::anti_alias::smaa::Smaa::default())
    } else {
        None
    }
}

/// Returns an optional TAA component for the 3D camera.
pub fn camera_taa(cfg: &GameConfig) -> Option<bevy::anti_alias::taa::TemporalAntiAliasing> {
    if cfg.antialiasing == "taa" {
        Some(bevy::anti_alias::taa::TemporalAntiAliasing::default())
    } else {
        None
    }
}

/// Returns an optional Bloom component.
pub fn camera_bloom(cfg: &GameConfig) -> Option<bevy::post_process::bloom::Bloom> {
    if cfg.bloom {
        Some(bevy::post_process::bloom::Bloom {
            intensity: cfg.bloom_intensity,
            ..Default::default()
        })
    } else {
        None
    }
}

/// Returns the Tonemapping component from config.
pub fn camera_tonemapping(cfg: &GameConfig) -> bevy::core_pipeline::tonemapping::Tonemapping {
    use bevy::core_pipeline::tonemapping::Tonemapping;
    match cfg.tonemapping.as_str() {
        "none" => Tonemapping::None,
        "reinhard" => Tonemapping::Reinhard,
        "aces" => Tonemapping::AcesFitted,
        "blender_filmic" => Tonemapping::BlenderFilmic,
        _ => Tonemapping::AgX,
    }
}

/// Returns an optional SSAO component.
pub fn camera_ssao(cfg: &GameConfig) -> Option<bevy::pbr::ScreenSpaceAmbientOcclusion> {
    if cfg.ssao {
        Some(bevy::pbr::ScreenSpaceAmbientOcclusion::default())
    } else {
        None
    }
}

/// Returns an optional MotionBlur component.
pub fn camera_motion_blur(cfg: &GameConfig) -> Option<bevy::post_process::motion_blur::MotionBlur> {
    if cfg.motion_blur {
        Some(bevy::post_process::motion_blur::MotionBlur::default())
    } else {
        None
    }
}

/// Bevy's DoF is physically based: focal length is derived from `sensor_height`
/// (Bevy default 18.66mm Super 35) and FOV. MM6's world units are far larger than
/// real-world meters, so we override `sensor_height` to a value that produces
/// visible blur at MM6 scale. Not user-tunable — this is a unit-system constant.
const DOF_SENSOR_HEIGHT: f32 = 10.0;

/// Returns an optional DepthOfField component tuned for MM6's world unit scale.
pub fn camera_dof(cfg: &GameConfig) -> Option<bevy::post_process::dof::DepthOfField> {
    if cfg.depth_of_field {
        Some(bevy::post_process::dof::DepthOfField {
            focal_distance: cfg.depth_of_field_distance,
            aperture_f_stops: cfg.depth_of_field_aperture,
            sensor_height: DOF_SENSOR_HEIGHT,
            ..default()
        })
    } else {
        None
    }
}

/// Returns an Exposure component.
/// Base EV100 of 14.5 matches outdoor daylight with physically-based light values.
/// cfg.exposure adjusts relative to this base.
pub fn camera_exposure(cfg: &GameConfig) -> bevy::camera::Exposure {
    bevy::camera::Exposure {
        ev100: 9.7 + cfg.exposure,
    }
}
// Valve Index controller grip-pose bindings for both hands.
fn suggest_valve_index_grip_bindings(
    actions: Res<ControllerActions>,
    mut bindings: MessageWriter<OxrSuggestActionBinding>,
) {
    bindings.write(OxrSuggestActionBinding {
        action: actions.left.as_raw(),
        interaction_profile: "/interaction_profiles/valve/index_controller".into(),
        bindings: vec![
            "/user/hand/left/input/grip/pose".into(),
        ],
    });

    bindings.write(OxrSuggestActionBinding {
        action: actions.right.as_raw(),
        interaction_profile: "/interaction_profiles/valve/index_controller".into(),
        bindings: vec![
            "/user/hand/right/input/grip/pose".into(),
        ],
    });
}

// Spawn matching laser beams attached to the two tracked controller poses.
fn spawn_vr_lasers(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let laser_mesh = meshes.add(Cuboid::new(0.003, 0.003, 6.0));

    let laser_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.1, 0.85, 1.0),
        unlit: true,
        ..default()
    });

    // A simple, controller-attached glove model. Geometry is authored in
    // OpenXR metres so it follows the same tracking-root scale as the lasers.
    let hand_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.78, 0.82, 0.88),
        metallic: 0.05,
        perceptual_roughness: 0.72,
        ..default()
    });
    let palm_mesh = meshes.add(Cuboid::new(0.095, 0.035, 0.115));
    let finger_mesh = meshes.add(Cuboid::new(0.019, 0.026, 0.072));
    let thumb_mesh = meshes.add(Cuboid::new(0.025, 0.027, 0.070));
    let wrist_mesh = meshes.add(Cuboid::new(0.070, 0.032, 0.055));

    // Left controller anchor.
    let left_anchor = commands
        .spawn((
            Transform::default(),
            XrTrackedLeftGrip,
        ))
        .id();

    spawn_index_hand(
        &mut commands, left_anchor, &palm_mesh, &finger_mesh, &thumb_mesh,
        &wrist_mesh, &hand_material, -1.0,
    );

    commands.spawn((
        Mesh3d(laser_mesh.clone()),
        MeshMaterial3d(laser_material.clone()),
        Transform::from_xyz(0.0, -2.12132, -2.12132).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_4)),
        ChildOf(left_anchor),
    ));

    // Right controller anchor.
    let right_anchor = commands
        .spawn((
            Transform::default(),
            XrTrackedRightGrip,
        ))
        .id();

    spawn_index_hand(
        &mut commands, right_anchor, &palm_mesh, &finger_mesh, &thumb_mesh,
        &wrist_mesh, &hand_material, 1.0,
    );

    commands.spawn((
        Mesh3d(laser_mesh),
        MeshMaterial3d(laser_material),
        Transform::from_xyz(0.0, -2.12132, -2.12132).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_4)),
        ChildOf(right_anchor),
    ));
}

// Spawn a low-poly hand beneath a tracked Index grip pose. The palm and four
// fingers point along local -Z; the thumb is mirrored for the opposite hand.
fn spawn_index_hand(
    commands: &mut Commands,
    anchor: Entity,
    palm_mesh: &Handle<Mesh>,
    finger_mesh: &Handle<Mesh>,
    thumb_mesh: &Handle<Mesh>,
    wrist_mesh: &Handle<Mesh>,
    material: &Handle<StandardMaterial>,
    thumb_side: f32,
) {
    commands.spawn((
        Mesh3d(palm_mesh.clone()),
        MeshMaterial3d(material.clone()),
        Transform::from_xyz(0.0, -0.005, -0.075),
        ChildOf(anchor),
    ));

    commands.spawn((
        Mesh3d(wrist_mesh.clone()),
        MeshMaterial3d(material.clone()),
        Transform::from_xyz(0.0, -0.005, 0.010),
        ChildOf(anchor),
    ));

    for (index, x) in [-0.034_f32, -0.011, 0.011, 0.034].into_iter().enumerate() {
        let length_offset = match index {
            1 | 2 => -0.008,
            0 => 0.008,
            _ => 0.014,
        };
        commands.spawn((
            Mesh3d(finger_mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_xyz(x, 0.0, -0.158 + length_offset),
            ChildOf(anchor),
        ));
    }

    commands.spawn((
        Mesh3d(thumb_mesh.clone()),
        MeshMaterial3d(material.clone()),
        Transform::from_xyz(thumb_side * 0.064, -0.002, -0.092)
            .with_rotation(Quat::from_rotation_y(thumb_side * 0.55)),
        ChildOf(anchor),
    ));
}

// The tracking utility publishes grip poses in XR tracking-space coordinates.
// Parent the visual anchors under XrTrackingRoot so those metre-based poses are
// transformed into the MM6 world alongside the headset/player camera.
fn attach_controller_visuals_to_tracking_root(
    mut commands: Commands,
    roots: Query<Entity, With<XrTrackingRoot>>,
    left: Query<Entity, (With<XrTrackedLeftGrip>, Without<ChildOf>)>,
    right: Query<Entity, (With<XrTrackedRightGrip>, Without<ChildOf>)>,
) {
    let Ok(root) = roots.single() else {
        // The XR session has not created its tracking root yet.
        return;
    };

    for anchor in left.iter().chain(right.iter()) {
        commands.entity(anchor).insert(ChildOf(root));
    }
}
