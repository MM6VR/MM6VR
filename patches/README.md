# Working VR Intro Checkpoint

This patch preserves the working MM6VR OpenMM integration.

- OpenMM base commit: d2ce717f53a441e73542c5f66d22fba04643c61a
- Patch: patches/openmm-vr-working-intro.patch
- Status: Original intro working again.
- Target: Valve Index.

To restore, apply the patch from the OpenMM checkout using:

git apply --check path-to/openmm-vr-working-intro.patch
git apply path-to/openmm-vr-working-intro.patch
