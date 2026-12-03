$ErrorActionPreference = "Stop"

# This patch fixes the menu's 2D camera order so it does not collide
# with the headset-tracked 3D camera (both were order 0).
$repo = $PSScriptRoot
$target = Join-Path $repo "openmm\src\screens\setup.rs"

if (-not (Test-Path -LiteralPath $target -PathType Leaf)) {
    Write-Host ""
    Write-Host "I couldn't find openmm\src\screens\setup.rs." -ForegroundColor Red
    Write-Host "Extract this ZIP directly into:"
    Write-Host "C:\MM6\MM6VR\MM6VR-main\third_party\openmm"
    Write-Host "Then double-click Apply-MM6VR-Camera-Fix.bat again."
    Read-Host "Press Enter to close"
    exit 1
}

$content = [System.IO.File]::ReadAllText($target)

$old = @'
    commands.spawn((
        Camera2d,
        bevy::ui::IsDefaultUiCamera,
        ScreenLayer("__camera__".into()),
    ));
'@

$new = @'
    commands.spawn((
        Camera2d,
        Camera {
            order: 1,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        bevy::ui::IsDefaultUiCamera,
        ScreenLayer("__camera__".into()),
    ));
'@

$count = [regex]::Matches($content, [regex]::Escape($old)).Count
if ($count -ne 1) {
    Write-Host ""
    Write-Host "Safety check failed: expected to find the original menu camera exactly once; found $count." -ForegroundColor Red
    Write-Host "No files were changed. Please send me this message."
    Read-Host "Press Enter to close"
    exit 1
}

$stamp = Get-Date -Format "yyyyMMdd_HHmmss"
$backup = "$target.before_menu_camera_order_fix_$stamp.bak"
Copy-Item -LiteralPath $target -Destination $backup

$updated = $content.Replace($old, $new)
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText($target, $updated, $utf8NoBom)

Write-Host ""
Write-Host "FIX APPLIED SUCCESSFULLY" -ForegroundColor Green
Write-Host "Changed only: openmm\src\screens\setup.rs"
Write-Host "Backup saved as: $backup"
Write-Host ""
Write-Host "The menu UI camera now renders at order 1, matching the game's other UI cameras."
Write-Host "No other source files or settings were changed."
Write-Host ""
Read-Host "Press Enter to close"
