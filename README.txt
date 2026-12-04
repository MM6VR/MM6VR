MM6VR Valve Index forward/strafe sensitivity update

This patch changes only:
third_party/openmm/openmm/src/game/player/input.rs

Behaviour:
- Forward/backward keeps the existing 0.15 deadzone.
- Left/right Index thumbstick input is ignored until 75% horizontal deflection.
- Beyond 75%, strafing ramps linearly from zero to full strength at the stick edge.
- Keyboard and regular gamepad movement are unchanged.
- vr_input.rs does not need to change; the uploaded version is unchanged.

Install:
1. Close MM6VR and wait for any Cargo build to finish.
2. Extract this ZIP into:
   C:\MM6\MM6VR\MM6VR-main
3. Allow the file to overwrite when prompted.
4. In PowerShell:
   cd C:\MM6\MM6VR\MM6VR-main\third_party\openmm
   cargo check -p openmm
5. If that succeeds, launch/test using your normal release command.

If strafing still feels too sensitive, we can raise INDEX_STRAFE_START to 0.80.
