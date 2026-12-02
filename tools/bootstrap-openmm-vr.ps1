$ErrorActionPreference = "Stop"

# MM6VR OpenMM VR bootstrap.
# This script modifies only the separate OpenMM checkout.
# Do NOT place original MM6 game files in the MM6VR Git repository.

$root = Split-Path -Parent $PSScriptRoot
$thirdParty = Join-Path $root "third_party"
$openmm = Join-Path $thirdParty "openmm"
$nl = [Environment]::NewLine

New-Item -ItemType Directory -Force -Path $thirdParty | Out-Null

if (-not (Test-Path (Join-Path $openmm ".git"))) {
    Write-Host "Cloning OpenMM..."
    git clone https://github.com/roarc0/openmm.git $openmm
} else {
    Write-Host "OpenMM checkout already exists."
}

Push-Location $openmm
try {
    git fetch --all --tags
    git checkout main
    git pull --ff-only
} finally {
    Pop-Location
}

$cargo = [IO.Path]::Combine($openmm, "openmm", "Cargo.toml")
$engine = [IO.Path]::Combine($openmm, "openmm", "src", "game", "rendering", "engine.rs")
$player = [IO.Path]::Combine($openmm, "openmm", "src", "game", "player", "mod.rs")

if (-not (Test-Path $cargo)) { throw "Missing OpenMM Cargo.toml: $cargo" }
if (-not (Test-Path $engine)) { throw "Missing OpenMM engine.rs: $engine" }
if (-not (Test-Path $player)) { throw "Missing OpenMM player/mod.rs: $player" }

$cargoText = Get-Content -Raw $cargo
$marker = 'bevy-framepace = "0.21"'
if (-not $cargoText.Contains("bevy_mod_openxr")) {
    if (-not $cargoText.Contains($marker)) { throw "Could not find bevy-framepace in OpenMM Cargo.toml." }
    $cargoAdd = $marker + $nl + 'bevy_mod_openxr = "0.5.0"' + $nl + 'bevy_xr_utils = "0.5.0"'
    $cargoText = $cargoText.Replace($marker, $cargoAdd)
    Set-Content -Path $cargo -Value $cargoText -NoNewline
    Write-Host "Added OpenXR dependencies."
} else {
    Write-Host "OpenXR dependencies already present."
}

$engineText = Get-Content -Raw $engine
$importMarker = 'use bevy::log::LogPlugin;'
if (-not $engineText.Contains("bevy_mod_openxr::add_xr_plugins")) {
    if (-not $engineText.Contains($importMarker)) { throw "Could not find LogPlugin import in engine.rs." }
    $engineImports = $importMarker + $nl + 'use bevy_mod_openxr::add_xr_plugins;' + $nl + 'use bevy_xr_utils::tracking_utils::TrackingUtilitiesPlugin;'
    $engineText = $engineText.Replace($importMarker, $engineImports)
}

$oldPlugins = 'app.add_plugins(plugins)' + $nl + '            .add_plugins(FramepacePlugin);'
if (-not $engineText.Contains("add_xr_plugins(plugins)")) {
    if (-not $engineText.Contains($oldPlugins)) { throw "Could not find OpenMM plugin chain in engine.rs." }
    $newPlugins = 'app.add_plugins(add_xr_plugins(plugins))' + $nl + '            .add_plugins(TrackingUtilitiesPlugin)' + $nl + '            .add_plugins(FramepacePlugin);'
    $engineText = $engineText.Replace($oldPlugins, $newPlugins)
}
Set-Content -Path $engine -Value $engineText -NoNewline

$playerText = Get-Content -Raw $player
$playerImportMarker = 'use bevy::prelude::*;'
if (-not $playerText.Contains("XrTrackedView")) {
    if (-not $playerText.Contains($playerImportMarker)) { throw "Could not find Bevy prelude import in player/mod.rs." }
    $playerImports = $playerImportMarker + $nl + 'use bevy_xr_utils::tracking_utils::XrTrackedView;'
    $playerText = $playerText.Replace($playerImportMarker, $playerImports)
}

$cameraPattern = 'Camera3d::default\(\),\s*XrTrackedView,\s*SpatialListener::new\(4\.0\),'
$cameraCount = [regex]::Matches($playerText, $cameraPattern).Count
if ($cameraCount -eq 0) {
    $oldCameraPattern = 'Camera3d::default\(\),\s*SpatialListener::new\(4\.0\),'
    $oldCameraCount = [regex]::Matches($playerText, $oldCameraPattern).Count
    if ($oldCameraCount -ne 1) { throw "Expected exactly one player camera component sequence; found $oldCameraCount." }
    $playerText = [regex]::Replace($playerText, $oldCameraPattern, ('Camera3d::default(),' + $nl + '            XrTrackedView,' + $nl + '            SpatialListener::new(4.0),'), 1)
    Write-Host "Attached XrTrackedView to the player camera."
} elseif ($cameraCount -eq 1) {
    Write-Host "XrTrackedView is already attached to the player camera."
} else {
    throw "Found multiple XR player camera component sequences; refusing to guess."
}
Set-Content -Path $player -Value $playerText -NoNewline

Write-Host ""
Write-Host "MM6VR OpenMM VR bootstrap complete."
Write-Host "OpenMM source: $openmm"
Write-Host ""
Write-Host "Next:"
Write-Host "  cd $openmm"
Write-Host "  cargo build --release"
Write-Host ""
Write-Host "Your original MM6 installation remains separate."
