# MM6VR implementation plan

## Chosen engine base

The current prototype uses **OpenMM** as the MM6 runtime base.

OpenMM is a Rust/Bevy reimplementation of Might & Magic VI and already provides MM6 data loading, terrain and indoor rendering, a first-person camera, menus, loading screens, and the playable game state.

## VR layer

The first integration targets OpenXR rather than hard-coding the Valve Index API.

SteamVR supports the Valve Index and provides an OpenXR runtime. This keeps the VR layer headset-agnostic while targeting the Index first.

For OpenMM's current Bevy 0.18 line, the prototype pins the Bevy OpenXR integration to the 0.5.x generation.

## First code changes

The bootstrap script:

1. Clones a clean OpenMM checkout.
2. Adds bevy_mod_openxr.
3. Adds bevy_xr_utils.
4. Routes OpenMM's normal Bevy plugin group through OpenXR.
5. Enables XR tracking utilities.
6. Marks the existing MM6 player camera as an XR tracked view.

The important design choice is that MM6's existing player/world systems stay in place. VR is added around the camera/rendering path instead of rewriting the game.

## Target behavior

At this stage:

- Valve Index headset provides the stereo views.
- Head pose controls the camera view.
- Existing MM6 menus remain the source of the UI.
- Existing MM6 opening/video path remains the source of the opening presentation.
- Existing MM6 game world remains the source of geometry, textures, lighting, NPCs, and maps.
- No VR hands are added.
- No motion-controller bindings are added.
- No teleport or artificial locomotion is added.

## Build/test order

1. Build the patched OpenMM checkout.
2. Launch with SteamVR running.
3. Confirm the headset receives an OpenXR session.
4. Confirm the MM6 menu renders.
5. Confirm the opening sequence can be reached.
6. Start a new game.
7. Confirm the player is standing in the MM6 world.
8. Rotate/tilt the head and verify the view follows.
9. Only after this works, begin controller/movement work.

## Important

The MM6 game files belong to the user's legally owned copy. They are intentionally excluded from this repository and must never be committed here.
