[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$project = Join-Path $repo 'projects/Test 3D World/Labs/Nieves'
$src = Join-Path $project 'Assets/Fracture'
$exe = Join-Path $repo 'target/release/plusd-vulkan.exe'
$out = Join-Path $repo ('target/nieves-wall-validation/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$null = New-Item -ItemType Directory -Path $out
$validation = $env:PLUSD_VK_VALIDATION
$sync = $env:VK_LAYER_VALIDATE_SYNC
Push-Location $repo
try {
    & cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
    if ($LASTEXITCODE) { throw 'Build failed' }
    $rebuild = Join-Path $out 'Muro.rebuilt.json'
    & $exe --cook-fracture "$src/Muro.glb" "$src/Muro.recipe.json" $rebuild
    if ($LASTEXITCODE -or (Get-FileHash $rebuild).Hash -ne (Get-FileHash "$src/Muro.baked.json").Hash) {
        throw 'Baked data did not reproduce from the original source'
    }
    $env:PLUSD_VK_VALIDATION = '1'
    $env:VK_LAYER_VALIDATE_SYNC = '1'
    function Invoke-Nieves($tag, [string[]]$flags) {
        $log = @(& $exe --nieves $project --fracture-wall-baked @flags 2>&1 |
            Tee-Object (Join-Path $out "$tag.log"))
        if ($LASTEXITCODE -or ($log -match 'Validation Error|VUID-|SYNC-HAZARD')) {
            $log | Out-Host
            throw "Vulkan check failed: $tag"
        }
        return $log
    }
    foreach ($stage in 'intact','impact','broken') {
        $png = Join-Path $out "$stage.png"
        $log = Invoke-Nieves $stage @('--fracture-preview',$stage,'--torch','--no-fracture-fx','--capture',$png)
        $wall = $log | Where-Object {[string]$_ -match 'nieves_glb_wall'} | ConvertFrom-Json
        if ($wall.pieces -ne 20 -or $wall.intact_joints -ne 43 -or $wall.interior_faces -ne 62 -or !(Test-Path -LiteralPath $png)) {
            throw "Wrong imported wall: $stage"
        }
    }
    if ((Get-FileHash "$out/intact.png").Hash -eq (Get-FileHash "$out/broken.png").Hash) {
        throw 'Wall remained visually unchanged'
    }
    $log = Invoke-Nieves 'walk' @('--fracture-check','--mute')
    $walk = $log | Where-Object {[string]$_ -match 'nieves_fracture_check'} | ConvertFrom-Json
    if (!$walk.imported_wall -or $walk.generated -ne 1 -or $walk.broken_bonds -lt 1 -or
        $walk.contacts -lt 1 -or ($walk.blocked_m[1] - $walk.end_m[1]) -lt 1.4) {
        throw 'Walking camera did not cross the real gap after the wall broke'
    }
    $walk | ConvertTo-Json -Depth 5 | Tee-Object (Join-Path $out 'result.json')
    Write-Host "Evidence: $out"
}
finally {
    $env:PLUSD_VK_VALIDATION = $validation
    $env:VK_LAYER_VALIDATE_SYNC = $sync
    Pop-Location
}
