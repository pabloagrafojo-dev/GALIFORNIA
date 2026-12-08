# Starts the title with the settings this fork is played with (README.md, "How to run it").
# It runs as the Series S, at 1280x720.
#   scripts\play.ps1 -Exe <path of your own copy's executable>
# -Safe         without the newer, faster ways (the first thing to try when something is wrong)
# -RayTracing   the title's own ray-traced indirect light: lit interiors, about a third slower
# -Build        target\diag (the default, the build all measurements are of) or target\release
# -More         other settings: -More @{VACA_PANEL='1'}
# Device-removed data keeps page faults only (VACA_D3D12_DRED=faults): the runtime's breadcrumbs
# after every command (=light) cost an RTX 2080 Ti about 37 ms of card time a frame. For a device
# loss: -More @{VACA_D3D12_DRED='light'}
# Run it from a normal window, not as administrator: the driver then keeps its shader cache elsewhere.
# These are the settings docs\findings.md was measured with. scripts\play-foxhound.ps1 and vaca.exe play set
# more since (the heaps' records at the submit, write-combined copies left on the card, the texture pool's): to
# compare with those, pass them with -More.
param(
    [Parameter(Mandatory)][string]$Exe,
    [switch]$Safe,
    [switch]$RayTracing,
    [ValidateSet('diag', 'release')][string]$Build = 'diag',
    [hashtable]$More = @{}
)
$settings = @{
    VACA_TEXTURE_NO_WAIT = '1'; VACA_RELAY = '2'; VACA_WIDE_BACK = '1'; VACA_CARD_REHASH_RUNS = '1'
    VACA_JOIN_COPIES = '1'; VACA_INDIRECT_WINDOW = '1'; VACA_RELAY_COPY = '1'; VACA_CARD_STEPS = '2'
    VACA_INDIRECT_BATCH = '2'; VACA_MAP_THREADS = '1'; VACA_TITLE_PRIORITIES = '0'; VACA_CARD_AWAKE = '0'
    VACA_SHOW_AFTER = '1'; VACA_AMBIENT = '0.8'; VACA_D3D12_DRED = 'faults'; VACA_SKIP_PIPELINES = 'none'
    VACA_DISPLAY_MODE = '1280x720'
}
if ($Safe) {
    $settings.VACA_UNDER_WIDE = '0'; $settings.VACA_LAND_ECHO = '0'
} else {
    $settings.VACA_THIN = '1'; $settings.VACA_JOIN_PARTS = '8'; $settings.VACA_UPLOAD_AHEAD = '1'
}
if ($RayTracing) { $settings.VACA_BVH_BUILDER = '1' }
foreach ($k in $More.Keys) { $settings[$k] = $More[$k] }

$vaca = Join-Path $PSScriptRoot "..\target\$Build\vaca.exe"
if (-not (Test-Path $vaca)) { Write-Host "No $vaca. Build it first (README.md)."; exit 1 }
if (-not (Test-Path $Exe)) { Write-Host "No $Exe."; exit 1 }
# (Other settings left over in this window go; where your files are, and which card, stay: the launcher's KEPT,
# apps\vaca\src\play.rs. Without VACA_HOME here the files went to %LOCALAPPDATA%, #751.)
$paths = 'VACA_MENU_PAD', 'VACA_HOME', 'VACA_ADAPTER', 'VACA_CONFIG', 'VACA_GAME_DIR', 'VACA_CACHE_DIR', 'VACA_DATA_DIR', 'VACA_STREAMLINE_DIR', 'VACA_FIDELITYFX_DIR', 'VACA_LOG'
Get-ChildItem Env:VACA_* | Where-Object { $_.Name -notin $paths } | ForEach-Object { Remove-Item "Env:$($_.Name)" }
foreach ($k in $settings.Keys) { Set-Item "Env:$k" $settings[$k] }
$Exe = (Resolve-Path $Exe).Path
Push-Location (Join-Path $PSScriptRoot '..')   # vaca.toml is looked for here
try { & $vaca run $Exe --console series-s --execute } finally { Pop-Location }
exit $LASTEXITCODE
