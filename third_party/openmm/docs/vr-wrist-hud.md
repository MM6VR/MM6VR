# VR Wrist HUD

## Current implementation

The VR runtime creates one tracked anchor for each Valve Index grip pose. Each
anchor is marked with both its side-specific tracking component
(`XrTrackedLeftGrip` or `XrTrackedRightGrip`) and `XrTracker`, which parents
it into the OpenXR tracking root.

A 3D wrist panel is spawned as a child of each anchor. The panel, accent strip,
four row surfaces, and text labels therefore inherit the tracked controller
pose and the tracking-root coordinate conversion.

- Left wrist: party panel with four character slots.
- Right wrist: quick-access panel with spells, inventory, map, and journal.
- Existing visible hand meshes and controller laser beams are retained.
- Desktop screen rendering and the original screen-action system are unchanged.

## Current limitations

This is the visual/tracking foundation only. The rows are not yet interactive
and the party slots do not yet display live health, mana, or character data.
The next implementation stage must add wrist-surface hit testing, controller
selection, and routing into the existing screen/game action systems. It must
not replace MM6 gameplay rules or invent a second inventory/character model.

## Coordinate and layout notes

Panel geometry is authored in metres in controller-local space. The OpenXR
tracking root converts tracked poses into MM6 world units. The panel is placed
above the wrist and tilted toward the player; the final offset and angle need
to be checked in the headset and tuned from runtime feedback.
