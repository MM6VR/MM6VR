$ErrorActionPreference = "Stop"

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
}
finally {
    Pop-Location
}

$cargo = Join-Path $openmm "openmm\Cargo.toml"
$engine = Join-Path $openmm "openmm\src\game\rendering\engine.rs"
$player = Join-Path $openmm "openmm\src\game\player\mod.rs"

if (-not (Test-Path $cargo)) {
    throw "Could not find OpenMM Cargo.toml: $cargo"
}

if (-not (Test-Path $engine)) {
    throw "Could not find OpenMM engine.rs: $engine"
}

if (-not (Test-Path $player)) {
    throw "Could not find OpenMM player/mod.rs: $player"
}

Write-Host "OpenMM source files found."

# Add the VR dependencies using line-based editing.
$cargoLines = [System.Collections.Generic.List[string]](Get-Content $cargo)

if (-not ($cargoLines -contains 'bevy_mod_openxr = "0.5.0"')) {
    $index = -1

    for ($i = 0; $i -lt $cargoLines.Count; $i++) {
        if ($cargoLines[$i] -eq 'bevy_framepace = "0.21"') {
            $index = $i
            break
        }
    }

    if ($index -lt 0) {
        throw "Could not find bevy-framepace dependency in Cargo.toml."
    }

    $cargoLines.Insert($index + 1, 'bevy_mod_openxr = "0.5.0"')
    $cargoLines.Insert($index + 2, 'bevy_xr_utils = "0.5.0"')

    Set-Content -Path $cargo -Value $cargoLines
    Write-Host "Added OpenXR dependencies."
}
else {
    Write-Host "OpenXR dependencies already present."
}

# Add OpenXR plugin imports.
$engineText = Get-Content -Raw $engine

if (-not $engineText.Contains("use bevy_mod_openxr::add_xr_plugins;")) {
    $marker = "use bevy::log::LogPlugin;"
    $addition = "use bevy::log::LogPlugin;" + [Environment]::NewLine +
                "use bevy_mod_openxr::add_xr_plugins;" + [Environment]::NewLine +
                "use bevy_xr_utils::tracking_utils::TrackingUtilitiesPlugin;"

    if (-not $engineText.Contains($marker)) {
        throw "Could not find LogPlugin import in engine.rs."
    }

    $engineText = $engineText.Replace($marker, $addition)
}

$oldPluginChain = "app.add_plugins(plugins)" + [Environment]::NewLine +
                  "            .add_plugins(FramepacePlugin)" + [Environment]::NewLine +
                  "            .insert_resource(initial_framepace);"

$newPluginChain = "app.add_plugins(add_xr_plugins(plugins))" + [Environment]::NewLine +
                  "            .add_plugins(TrackingUtilitiesPlugin)" + [Environment]::NewLine +
                  "            .add_plugins(FramepacePlugin)" + [Environment]::NewLine +
                  "            .insert_resource(initial_framepace);"

if ($engineText.Contains($oldPluginChain)) {
    $engineText = $engineText.Replace($oldPluginChain, $newPluginChain)
}
elseif (-not $engineText.Contains("add_xr_plugins(plugins)")) {
    throw "Could not find the expected OpenMM plugin chain in engine.rs."
}
Set-Content -Path $engine -Value $engineText -NoNewline

# Make the OpenMM player camera follow the XR tracked view.
$playerText = Get-Content -Raw $player

if (-not $playerText.Contains("use bevy_xr_utils::tracking_utils::XrTrackedView;")) {
    $marker = "use bevy::prelude::*;"
    $addition = "use bevy::prelude::*;" + [Environment]::NewLine +
                "use bevy_xr_utils::tracking_utils::XrTrackedView;"

    if (-not $playerText.Contains($marker)) {
        throw "Could not find Bevy prelude import in player/mod.rs."
    }

    $playerText = $playerText.Replace($marker, $addition)
}

$oldCamera = "Camera3d::default()," + [Environment]::NewLine +
             "            SpatialListener::new(4.0),"

$newCamera = "Camera3d::default()," + [Environment]::NewLine +
             "            XrTrackedView," + [Environment]::NewLine +
             "            SpatialListener::new(4.0),"

if ($playerText.Contains($oldCamera)) {
    $playerText = $playerText.Replace($oldCamera, $newCamera)
}
elseif (-not $playerText.Contains("XrTrackedView")) {
    throw "Could not find the expected OpenMM camera components."
}

Set-Content -Path $player -Value $playerText -NoNewline

Write-Host ""
Write-Host "=============================================="
Write-Host " MM6VR OpenMM VR bootstrap complete!"
Write-Host "=============================================="
Write-Host ""
Write-Host "OpenMM source:"
Write-Host "  $openmm"
Write-Host ""
Write-Host "Next build:"
Write-Host "  cd $openmm"
Write-Host "  cargo build --release"
Write-Host ""
Write-Host "The original MM6 installation has NOT been modified."



