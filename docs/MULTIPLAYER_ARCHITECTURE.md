# MM6VR multiplayer architecture

## Product requirement

MM6VR is a two-player cooperative VR RPG from its architectural foundation. Multiplayer is not a later add-on and must not be excluded from the first playable-world design.

The initial co-op format preserves the original four-character Might & Magic VI party:

- Player 1 owns and controls party slots 1 and 2.
- Player 2 owns and controls party slots 3 and 4.
- Each player selects a lead character during party setup.
- The selected lead character determines the visible 3D avatar for that player in the shared world.
- Both players participate in one shared adventure, world state, combat, progression, and party.

The original MM6 game data remains external and must never be committed to this repository.

## Non-negotiable architecture rules

1. **One authoritative simulation.** The host/server owns the canonical game state: party state, world state, NPCs, enemies, combat outcomes, quest flags, map transitions, loot, and random outcomes.
2. **Single-player uses the same path.** A solo session runs as a local host with one connected player. Do not create a separate single-player simulation that would later need to be replaced.
3. **Clients send intent, not truth.** Clients send validated inputs/actions (movement, selected party-member commands, interaction requests, attack/spell requests). The authority validates and applies them, then replicates results.
4. **Stable party identity.** Four party-member slots have stable IDs independent of network peer IDs, entity IDs, or which player is hosting.
5. **Explicit ownership.** A session assigns slots 1–2 to Player 1 and slots 3–4 to Player 2 by default. Ownership is represented as session data and validated by the authority, not inferred from local UI state.
6. **Local VR pose stays local.** Headset tracking and controller pose are sampled locally. Only the avatar/body representation and explicitly shared gestures are replicated; raw camera pose must not become authoritative world movement.
7. **Presentation is separated from simulation.** Rendering, VR camera rigs, local input devices, and UI must not own canonical gameplay state. A remote player must be representable without creating a second local player camera.
8. **Network loss is a game state.** Handle join/leave, disconnect, reconnect policy, host shutdown, and save consistency deliberately; do not silently fork world state.

## Session and authority model

Start with a **host-authoritative cooperative session** for two players. One player hosts the session and runs the authoritative simulation; the other joins as a client. Keep transport and serialization behind a small networking boundary so the transport can be changed without rewriting gameplay systems.

For development and solo play, launch the same authoritative session in-process (local host). This ensures that the solo path exercises the same command validation, ownership, state transitions, and save rules as co-op.

Do not commit to a particular networking crate until it has been checked against the project's actual Bevy version, target platforms, reliability/ordering requirements, and maintenance status. Record the selected transport and protocol version here before implementation.

## Replicated state and commands

The protocol should be versioned and should distinguish reliable state changes from frequent transient updates.

### Authority-to-client state

At minimum, plan to replicate:

- Session identity, protocol version, player identity, and slot ownership.
- Four party members: class, attributes, level/experience, health/mana, conditions, equipment, inventory, and selected/active status.
- Shared world/map identity, map transitions, world time, quest/story flags, doors/containers, NPC and monster state.
- Combat state, validated damage/healing, spell effects, loot results, and other authoritative outcomes.
- Remote player avatar identity, appearance/equipment, world transform, and animation-relevant state.
- Save/checkpoint revision and host/session lifecycle events.

### Client-to-authority commands

Clients request actions rather than writing state directly:

- Input/movement intent for the player-controlled avatar.
- Commands for the two party slots owned by that player.
- Interactions, dialogue choices, target selection, attacks, spells, item use, equipment changes, and party-management actions.
- Character selection and ready state during the lobby/party setup phase.

The authority checks slot ownership, game rules, range, cooldowns, resources, and current game state before applying each command.

Use reliable ordered delivery for important discrete events (party changes, inventory/equipment, combat outcomes, quest flags, map transitions, save revisions). Use appropriately rate-limited/latest-value updates for continuous movement and avatar presentation. Avoid sending full world state every frame; use snapshots for initial join/recovery and incremental updates during play.

## Character selection and world representation

Character selection must create persistent character identity and appearance data, not merely change a local portrait.

- Each player chooses a lead character from their two owned party slots.
- The chosen lead character is rendered as that player's 3D world avatar.
- The other owned party member remains a fully simulated party member and can be commanded by that player.
- The other player's lead avatar is visible in the shared world.
- Class, face/portrait identity, body model, armor, weapon, shield, and equipment appearance derive from the selected character data.
- Gameplay statistics and equipment remain attached to the individual party-member ID, not to the avatar mesh.

The precise first-person/third-person camera presentation can be refined during VR implementation, but the data model must support remote player avatars from the start.

## OpenMM integration constraints discovered during initial review

The current upstream OpenMM player implementation is single-player-shaped:

- `PlayerPlugin` spawns one `Player` on entry to `GameState::Game`.
- Several systems use `Query::single()` / `single_mut()` for the player and primary window.
- `sync_player_to_world_state` copies one local `Player` transform into a global `WorldState.player`.
- Player input and movement systems are registered as local per-frame systems.
- The current `ActiveSave` and spawn logic are wired around one active party/player context.

These are not reasons to abandon OpenMM; they are concrete seams that must be separated before multiplayer can be safely added. Do not simply spawn a second copy of the current `Player` entity and expect the existing singleton systems to work.

The implementation should distinguish:
- local input/controller rig;
- local VR camera/head tracking rig;
- network session/player identity;
- replicated player/avatar entity;
- four stable party-member entities/state records;
- authoritative world/party simulation state.

Audit every singleton player query and every global single-player resource before enabling a second peer.

## Phased implementation

### Phase A — architecture and seams

- Keep the existing VR build path working.
- Introduce stable session/player/party-member identifiers and explicit ownership types.
- Separate local input and camera ownership from replicated player/avatar and authoritative party/world state.
- Replace assumptions that there is exactly one network player with queries keyed by identity/ownership.
- Add tests for slot ownership and command validation.

### Phase B — local authoritative session

- Run solo play through a local authoritative session.
- Route player and party actions through the same command interface that network clients will use.
- Add snapshot creation/application and protocol versioning.
- Verify save/load does not duplicate or fork party/world state.

### Phase C — two-peer vertical slice

- Host and client can join one session.
- Player 1 controls slots 1–2; Player 2 controls slots 3–4.
- Both see the same map and each other's lead avatar.
- Movement, map transitions, and a basic combat interaction stay synchronized.
- Disconnect and reconnect behavior is tested.

### Phase D — full cooperative gameplay

- Synchronize all party, inventory, equipment, dialogue, quest, combat, loot, and progression systems.
- Add lobby/character selection, ready checks, save ownership, error recovery, and compatibility checks.
- Test VR frame pacing independently from network update rates.

## Acceptance tests

- Solo mode runs as a local host and uses the network command/state path.
- A second peer joins without creating a second authoritative world.
- Player 1 cannot issue commands for slots 3–4; Player 2 cannot issue commands for slots 1–2.
- Both peers agree on party member IDs, health, inventory, equipment, quest flags, map, and combat outcomes.
- Each peer sees the other player's selected lead-character avatar.
- A client cannot directly authoritatively set health, inventory, loot, quest flags, or enemy state.
- A disconnect does not create divergent saves or duplicate rewards.
- VR head tracking remains local and responsive even when network updates are delayed.

## Current limitation

This document establishes the required architecture; it does not claim that networking is implemented yet. The current OpenMM bootstrap is still a VR bootstrap. Multiplayer implementation must be added in deliberate, testable stages without destabilizing the user's in-progress VR build.
