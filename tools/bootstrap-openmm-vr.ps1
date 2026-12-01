$ErrorActionPreference = "Stop"

# MM6VR bootstrap
# Downloads a clean copy of OpenMM and applies the small VR integration layer.
# Original MM6 data is NOT copied into this repository.

$root = Split-Path -Parent $PSScriptRoot
$thirdParty = Join-Path $root "third_party"
$openmm = Join-Path $thirdParty "openmm"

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

if (-not (Test-Path $cargo) -or -not (Test-Path $engine) -or -not (Test-Path $player)) {
    throw "OpenMM source layout is not what this bootstrap expects."
}

$cargoText = Get-Content -Raw $cargo
if ($cargoText -notmatch "bevy_mod_openxr") {
    $marker = 'bevy-framepace = "0.21"'
    $addition = $marker + [Environment]::NewLine + 'bevy_mod_openxr = "0.5.0"' + [Environment]::NewLine + 'bevy_xr_utils = "0.5.0"'
    if ($cargoText.Contains($marker)) {
        $cargoText = $cargoText.Replace($marker, $addition)
        Set-Content -Path $cargo -Value $cargoText -NoNewline
    } else {
        throw "Could not find the bevy-framepace dependency in OpenMM Cargo.toml."
    }
}

$engineText = Get-Content -Raw $engine
if ($engineText -notmatch "bevy_mod_openxr::add_xr_plugins") {
    $marker = 'use bevy::log::LogPlugin;'
    $addition = $marker + [Environment]::NewLine + 'use bevy_mod_openxr::add_xr_plugins;' + [Environment]::NewLine + 'use bevy_xr_utils::tracking_utils::TrackingUtilitiesPlugin;'
    if ($engineText.Contains($marker)) {
        $engineText = $engineText.Replace($marker, $addition)
    } else {
        throw "Could not find the LogPlugin import in OpenMM engine.rs."
    }
}

$oldPlugins = 'app.add_plugins(plugins)' + [Environment]::NewLine + '            .add_plugins(FramepacePlugin);'
$newPlugins = 'app.add_plugins(add_xr_plugins(plugins))' + [Environment]::NewLine + '            .add_plugins(TrackingUtilitiesPlugin)' + [Environment]::NewLine + '            .add_plugins(FramepacePlugin);'
if ($engineText.Contains($oldPlugins)) {
    $engineText = $engineText.Replace($oldPlugins, $newPlugins)
} elseif ($engineText -notmatch "add_xr_plugins\(plugins\)") {
    throw "Could not find the expected OpenMM plugin chain in engine.rs."
}
Set-Content -Path $engine -Value $engineText -NoNewline

$playerText = Get-Content -Raw $player
if ($playerText -notmatch "XrTrackedView") {
    $marker = 'use bevy::prelude::*;'
    $addition = $marker + [Environment]::NewLine + 'use bevy_xr_utils::tracking_utils::XrTrackedView;'
    if ($playerText.Contains($marker)) {
        $playerText = $playerText.Replace($marker, $addition)
    } else {
        throw "Could not find the Bevy prelude import in player/mod.rs."
    }
}

$oldCamera = 'Camera3d::default(),' + [Environment]::NewLine + '            SpatialListener::new(4.0),'
$newCamera = 'Camera3d::default(),' + [Environment]::NewLine + '            XrTrackedView,' + [Environment]::NewLine + '            SpatialListener::new(4.0),'
if ($playerText.Contains($oldCamera)) {
    $playerText = $playerText.Replace($oldCamera, $newCamera)
} elseif ($playerText -notmatch "XrTrackedView") {
    throw "Could not find the expected OpenMM player camera components."
}
Set-Content -Path $player -Value $playerText -NoNewline

Write-Host ""
Write-Host "MM6VR OpenMM VR bootstrap complete."
Write-Host "OpenMM source: $openmm"
Write-Host ""
Write-Host "Next build:"
Write-Host "  cd $openmm"
Write-Host "  cargo build --release"
Write-Host ""
Write-Host "Place/copy your own MM6 installation data where OpenMM expects it."
Write-Host "Do not commit MM6 game data to the MM6VR repository."
