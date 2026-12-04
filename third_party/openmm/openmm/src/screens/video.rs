//! Inline SMK video playback: spawning and per-frame tick.

use bevy::asset::RenderAssetUsages;
use bevy::ecs::message::MessageWriter;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use openmm_data::assets::SmkDecoder;
use bevy_xr_utils::actions::XRUtilsActionState;

use super::runtime::{InlineVideo, ScreenActions, ScreenLayer};
use super::setup::{VrMenuCamera, VrMenuRenderTarget};
use super::{REF_H, REF_W, VideoElement};
use crate::assets::GameAssets;
use crate::game::optional::OptionalWrite;

// ── Video spawning ──────────────────────────────────────────────────────────

pub(super) fn spawn_video_element(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    audio_sources: &mut Assets<AudioSource>,
    vid: &VideoElement,
    layer_tag: &ScreenLayer,
    game_assets: &GameAssets,
) {
    let Some(bytes) = game_assets.smk_bytes(&vid.video) else {
        warn!(
            "video element '{}': '{}' not found in Anims VID archives",
            vid.id, vid.video
        );
        return;
    };

    let mut decoder = match SmkDecoder::new(bytes.clone()) {
        Ok(d) => d,
        Err(e) => {
            warn!("video element '{}': failed to decode '{}': {e}", vid.id, vid.video);
            return;
        }
    };

    let native_w = decoder.width;
    let native_h = decoder.height;
    let spf = if decoder.fps > 0.0 {
        1.0 / decoder.fps
    } else {
        1.0 / 15.0
    };

    if decoder.audio.is_some()
        && let Some(wav) = game_assets.smk_audio(&vid.video)
        && !wav.is_empty()
    {
        let handle = audio_sources.add(AudioSource { bytes: wav.into() });
        let mode = if vid.looping {
            bevy::audio::PlaybackMode::Loop
        } else {
            bevy::audio::PlaybackMode::Despawn
        };
        commands.spawn((
            AudioPlayer(handle),
            PlaybackSettings { mode, ..default() },
            layer_tag.clone(),
        ));
    }

    let mut image = Image::new_fill(
        Extent3d {
            width: native_w,
            height: native_h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0, 0, 0, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.usage =
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    if let Some(rgba) = decoder.next_frame() {
        image.data = Some(rgba);
    }
    let image_handle = images.add(image);

    let (w, h) = if vid.size.0 > 0.0 && vid.size.1 > 0.0 {
        vid.size
    } else {
        (native_w as f32, native_h as f32)
    };

    let initial_vis = if vid.hidden {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };

    let _video_entity = commands.spawn((
        ImageNode::new(image_handle.clone()),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(vid.position.0 / REF_W * 100.0),
            top: Val::Percent(vid.position.1 / REF_H * 100.0),
            width: Val::Percent(w / REF_W * 100.0),
            height: Val::Percent(h / REF_H * 100.0),
            ..default()
        },
        ZIndex(vid.z),
        initial_vis,
        layer_tag.clone(),
        InlineVideo {
            decoder,
            image_handle,
            frame_timer: 0.0,
            spf,
            looping: vid.looping,
            skippable: vid.skippable,
            on_end: vid.on_end.clone(),
            smk_bytes: bytes,
            finished: false,
            life_timer: 0.0,
        },
    ));

    info!(
        "video element '{}': '{}' ({}x{}, {:.1}fps, loop={})",
        vid.id,
        vid.video,
        native_w,
        native_h,
        1.0 / spf,
        vid.looping
    );
}

// ── VR menu surface ─────────────────────────────────────────────────────────

#[derive(Component)]
pub(super) struct VrMenuPlaneSpawned;

/// Display the menu UI render texture on a fixed world-space plane in front of
/// the tracked headset camera. The plane is tagged as a camera entity so the
/// normal screen teardown removes it when leaving the menu.
pub(super) fn spawn_vr_menu_plane(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    cameras: Query<&GlobalTransform, With<VrMenuCamera>>,
    targets: Res<VrMenuRenderTarget>,
    existing: Query<(), With<VrMenuPlaneSpawned>>,
) {
    if !existing.is_empty() {
        return;
    }

    let Some(image_handle) = targets.image.as_ref() else {
        return;
    };
    let Ok(camera_transform) = cameras.single() else {
        return;
    };

    let camera_pose = camera_transform.compute_transform();
    let position = camera_pose.translation
        + Vec3::Y * 0.9
        + camera_pose.rotation * Vec3::new(0.0, 0.0, -2.0);

    let mesh = meshes.add(Rectangle::new(2.0, 1.5));
    let material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        base_color_texture: Some(image_handle.clone()),
        unlit: true,
        cull_mode: None,
        ..default()
    });

    commands.spawn((
        Mesh3d(mesh),
        MeshMaterial3d(material),
        Transform {
            translation: position,
            rotation: camera_pose.rotation,
            ..default()
        },
        Visibility::Visible,
        VrMenuPlaneSpawned,
        ScreenLayer("__camera__".into()),
    ));
}
/// One world-space anchor shared by every intro video in the current menu visit.
/// This prevents sequential videos from appearing at different places when the
/// player turns their head between clips.
#[derive(Resource, Default)]
pub(super) struct VrVideoAnchor(Option<Transform>);

/// Clear the anchor when leaving the menu so the next visit captures a fresh pose.
pub(super) fn reset_vr_video_anchor(mut anchor: ResMut<VrVideoAnchor>) {
    anchor.0 = None;
}

/// Marks the desktop video entity after its matching VR surface has been spawned.
#[derive(Component)]
pub(super) struct VrVideoPlaneSpawned;

/// Links a headset-mounted video surface to its source UI/video entity.
#[derive(Component)]
pub(super) struct VrVideoPlane {
    source: Entity,
}

/// Create a world-space copy of each inline video at the headset's current
/// viewing direction. The plane is deliberately not parented to the camera:
/// after spawning, it remains fixed while the player looks around.
///
/// The original ImageNode is deliberately retained for desktop playback. Both
/// render paths use the same Image asset, so video_tick updates both at once.
pub(super) fn spawn_vr_video_planes(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    cameras: Query<&GlobalTransform, With<VrMenuCamera>>,
    mut anchor: ResMut<VrVideoAnchor>,
    videos: Query<(Entity, &InlineVideo, &Visibility), Without<VrVideoPlaneSpawned>>,
) {
    let Ok(camera_transform) = cameras.single() else {
        // The OpenXR tracked view may be created a frame after the menu screen.
        // Leave videos unmarked so they can be picked up on the next update.
        return;
    };

    // Capture the first camera pose once per menu visit. Every later video
    // reuses this same world-space anchor, even if the player turns between
    // clips. The planes are not parented to the camera, so head movement does
    // not move or rotate them.
    let camera_pose = anchor
        .0
        .get_or_insert_with(|| camera_transform.compute_transform())
        .clone();
    // XrTrackedView in this menu setup can be rooted at floor level. Lift the
    // shared anchor by a standing eye-height offset in world-up (Y), then place
    // the screen two metres forward. This keeps the video upright even if the
    // player is looking up or down when the first clip starts.
    const VR_INTRO_EYE_HEIGHT_OFFSET: f32 = 0.9;
    let video_position = camera_pose.translation
        + Vec3::Y * VR_INTRO_EYE_HEIGHT_OFFSET
        + camera_pose.rotation * Vec3::new(0.0, 0.0, -2.0);
    let video_rotation = camera_pose.rotation;

    for (source, video, source_visibility) in &videos {
        let width = 2.0_f32;
        let aspect = video.decoder.width as f32 / video.decoder.height.max(1) as f32;
        let height = width / aspect.max(0.01);

        let mesh = meshes.add(Rectangle::new(width, height));
        let material = materials.add(StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(video.image_handle.clone()),
            unlit: true,
            cull_mode: None,
            ..default()
        });

        commands.entity(source).insert(VrVideoPlaneSpawned);
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(material),
            Transform {
                translation: video_position,
                rotation: video_rotation,
                ..default()
            },
            source_visibility.clone(),
            VrVideoPlane { source },
        ));
    }
}

/// Mirror hidden/visible state from the original UI element and remove the
/// headset surface when its source video finishes or its screen is closed.
pub(super) fn sync_vr_video_planes(
    mut commands: Commands,
    sources: Query<&Visibility, (With<InlineVideo>, Without<VrVideoPlane>)>,
    mut planes: Query<(Entity, &VrVideoPlane, &mut Visibility), (Without<InlineVideo>, With<VrVideoPlane>)>,
) {
    for (entity, plane, mut visibility) in &mut planes {
        if let Ok(source_visibility) = sources.get(plane.source) {
            visibility.clone_from(source_visibility);
        } else {
            commands.entity(entity).despawn();
        }
    }
}

/// Mark the material that samples a video's image as modified.
///
/// Bevy versions used by OpenMM do not always propagate a changed Image asset
/// to an existing StandardMaterial that references it. Re-marking the
/// material makes the renderer refresh the texture binding for the VR plane.
fn mark_vr_video_materials_changed(
    source: Entity,
    vr_planes: &Query<(&VrVideoPlane, &MeshMaterial3d<StandardMaterial>)>,
    materials: &mut Assets<StandardMaterial>,
) {
    for (plane, material) in vr_planes.iter() {
        if plane.source == source {
            // `get_mut` emits AssetEvent::Modified, which forces the material
            // to be extracted again by Bevy's render asset pipeline.
            let _ = materials.get_mut(&material.0);
        }
    }
}

/// Advance inline video frames and dispatch on_end actions.
pub(super) fn video_tick(
    mut commands: Commands,
    time: Res<Time>,
    mut query: Query<(Entity, &mut InlineVideo)>,
    mut images: ResMut<Assets<Image>>,
    vr_planes: Query<(&VrVideoPlane, &MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut actions: Option<MessageWriter<ScreenActions>>,
    vr_trigger: Query<&XRUtilsActionState, With<super::runtime::VrMenuTriggerAction>>,
) {
    let right_trigger_pressed = vr_trigger.iter().any(|state| matches!(
        state,
        XRUtilsActionState::Bool(state) if state.current_state && state.changed_since_last_sync
    ));

    for (entity, mut vid) in &mut query {
        if vid.finished {
            continue;
        }
        vid.life_timer += time.delta_secs();

        // Skip check.
        // Ignore skips in the first 100ms to prevent "leaked" inputs from previous screens.
        if vid.skippable
            && vid.life_timer > 0.1
            && (keys.just_pressed(KeyCode::Escape) || right_trigger_pressed)
        {
            vid.finished = true;
            if !vid.on_end.is_empty() {
                actions.try_write(ScreenActions {
                    actions: vid.on_end.clone(),
                });
            }
            commands.entity(entity).despawn();
            continue;
        }

        vid.frame_timer += time.delta_secs();

        // Process all frames that should have occurred since the last update.
        // Using a while loop ensures we catch up if the game frame rate hits a snag.
        while vid.frame_timer >= vid.spf {
            vid.frame_timer -= vid.spf;

            match vid.decoder.next_frame() {
                Some(rgba) => {
                    let image_updated = if let Some(img) = images.get_mut(&vid.image_handle) {
                        img.data = Some(rgba);
                        true
                    } else {
                        false
                    };
                    if image_updated {
                        mark_vr_video_materials_changed(entity, &vr_planes, &mut materials);
                    }
                }
                None => {
                    if vid.looping {
                        // Restart decoder from beginning.
                        match SmkDecoder::new(vid.smk_bytes.clone()) {
                            Ok(mut new_dec) => {
                                // Immediately fetch the first frame of the new loop to prevent
                                // a one-frame "blank" or "last-frame" gap.
                                if let Some(rgba) = new_dec.next_frame()
                                    && let Some(img) = images.get_mut(&vid.image_handle)
                                {
                                    img.data = Some(rgba);
                                    mark_vr_video_materials_changed(
                                        entity,
                                        &vr_planes,
                                        &mut materials,
                                    );
                                }
                                vid.decoder = new_dec;
                                // Note: we keep the remaining frame_timer to preserve timing alignment.
                            }
                            Err(e) => {
                                warn!("video element '{}': loop restart failed: {e}", vid.id_str());
                                vid.finished = true;
                                break;
                            }
                        }
                    } else {
                        vid.finished = true;
                        if !vid.on_end.is_empty() {
                            actions.try_write(ScreenActions {
                                actions: vid.on_end.clone(),
                            });
                        }
                        commands.entity(entity).despawn();
                        break; // Stop processing frames for this despawned entity.
                    }
                }
            }
        }
    }
}

impl InlineVideo {
    fn id_str(&self) -> &str {
        // Simple helper for error logging since InlineVideo doesn't store the ID string directly.
        "InlineVideo"
    }
}

