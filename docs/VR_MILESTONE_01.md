# MM6VR — Milestone 1

## Objective

Get the player wearing a Valve Index into the Might & Magic VI 3D world with head tracking.

## Required path

**Valve Index → VR runtime → MM6 presentation → main menu → opening sequence → New Game → 3D world**

## Acceptance criteria

- The headset is detected by the VR runtime.
- A stereoscopic VR view is displayed.
- The MM6 main menu can be reached.
- The opening sequence can be watched.
- Starting a new game reaches the playable 3D world.
- Moving/rotating the player's head changes the in-game view naturally.
- No VR hands or controller gameplay is required yet.

## Design rule

Do not redesign MM6 for VR at this stage. Preserve the original game wherever possible and add only the minimum VR layer required to enter the world.

## Development order

1. Establish the prototype/runtime foundation.
2. Load or connect to the MM6 rendering path.
3. Initialize the Valve Index/OpenVR-compatible headset path.
4. Render the scene stereoscopically.
5. Verify the original menu and opening sequence.
6. Verify New Game reaches the 3D world.
7. Add head-pose camera control.
8. Test stability and frame pacing.

## Out of scope

- Motion controllers
- VR hands
- Teleport movement
- Room-scale interaction
- Combat redesign
- VR UI redesign
- Multiplayer
