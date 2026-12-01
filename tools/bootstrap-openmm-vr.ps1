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

$cargo = Join-Path $openmm "openmm\Cargo.toml"
$engine = Join-Path $openmm "openmm\src\game\rendering\engine.rs"
$player = Join-Path $openmm "openmm\src\game\player\mod.rs"

if (-not (Test-Path $cargo) -or -not (Test-Path $engine) -or -not (Test-Path $player)) {
    throw "OpenMM source layout is not what this bootstrap expects."
}

$cargoText = Get-Content -Raw $cargo
if ($cargoText -notmatch 'bevy_mod_openxr') {
    $cargoReplacement = 'bevy-framepace = "0.21"' + [Environment]::NewLine + 'bevy_mod_openxr = "0.5.0"' + [Environment]::NewLine + 'bevy_xr_utils = "0.5.0"'
    $cargoText = $cargoText -replace '(?m)^bevy-framepace = "0\.21"\r?
    Set-Content -Path $cargo -Value $cargoText -NoNewline
}

$engineText = Get-Content -Raw $engine
if ($engineText -notmatch 'bevy_mod_openxr::add_xr_plugins') {
    $engineImports = 'use bevy::log::LogPlugin;' + [Environment]::NewLine + 'use bevy_mod_openxr::add_xr_plugins;' + [Environment]::NewLine + 'use bevy_xr_utils::tracking_utils::TrackingUtilitiesPlugin;'
    $engineText = $engineText -replace 'use bevy::log::LogPlugin;', $engineImports
}
$engineText = $engineText.Replace('app.add_plugins(plugins)' + [Environment]::NewLine + '            .add_plugins(FramepacePlugin);', 'app.add_plugins(add_xr_plugins(plugins))' + [Environment]::NewLine + '            .add_plugins(TrackingUtilitiesPlugin)' + [Environment]::NewLine + '            .add_plugins(FramepacePlugin);')
Set-Content -Path $engine -Value $engineText -NoNewline

$playerText = Get-Content -Raw $player
if ($playerText -notmatch 'XrTrackedView') {
    $playerImports = 'use bevy::prelude::*;' + [Environment]::NewLine + 'use bevy_xr_utils::tracking_utils::XrTrackedView;'
    $playerText = $playerText -replace 'use bevy::prelude::\*;', $playerImports
}
$playerText = $playerText.Replace('Camera3d::default(),' + [Environment]::NewLine + '            SpatialListener::new(4.0),', 'Camera3d::default(),' + [Environment]::NewLine + '            XrTrackedView,' + [Environment]::NewLine + '            SpatialListener::new(4.0),')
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
, $cargoReplacement
    Set-Content -Path $cargo -Value $cargoText -NoNewline
}

$engineText = Get-Content -Raw $engine
if ($engineText -notmatch 'bevy_mod_openxr::add_xr_plugins') {
    $engineText = $engineText -replace 'use bevy::log::LogPlugin;', 'use bevy::log::LogPlugin;' + [Environment]::NewLine + 'use bevy_mod_openxr::add_xr_plugins;' + [Environment]::NewLine + 'use bevy_xr_utils::tracking_utils::TrackingUtilitiesPlugin;'
}
$engineText = $engineText.Replace('app.add_plugins(plugins)' + [Environment]::NewLine + '            .add_plugins(FramepacePlugin);', 'app.add_plugins(add_xr_plugins(plugins))' + [Environment]::NewLine + '            .add_plugins(TrackingUtilitiesPlugin)' + [Environment]::NewLine + '            .add_plugins(FramepacePlugin);')
Set-Content -Path $engine -Value $engineText -NoNewline

$playerText = Get-Content -Raw $player
if ($playerText -notmatch 'XrTrackedView') {
    $playerText = $playerText -replace 'use bevy::prelude::\*;', 'use bevy::prelude::*;' + [Environment]::NewLine + 'use bevy_xr_utils::tracking_utils::XrTrackedView;'
}
$playerText = $playerText.Replace('Camera3d::default(),' + [Environment]::NewLine + '            SpatialListener::new(4.0),', 'Camera3d::default(),' + [Environment]::NewLine + '            XrTrackedView,' + [Environment]::NewLine + '            SpatialListener::new(4.0),')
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
