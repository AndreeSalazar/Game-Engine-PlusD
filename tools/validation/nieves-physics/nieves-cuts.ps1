[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$repo=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$project=Join-Path $repo 'projects/Test 3D World/Labs/Nieves'
$exe=Join-Path $repo 'target/release/plusd-vulkan.exe'
$out=Join-Path $repo ('target/nieves-cortes/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$null=New-Item -Type Directory $out
$prior=$env:PLUSD_VK_VALIDATION
$priorSync=$env:VK_LAYER_VALIDATE_SYNC
$images=@{}
Push-Location $repo
try {
    & cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
    if ($LASTEXITCODE) {throw 'Falló la compilación de Nieves'}
    $env:PLUSD_VK_VALIDATION='1'
    $env:VK_LAYER_VALIDATE_SYNC='1'
    foreach ($look in 'cortes','cajas') {
        $png=Join-Path $out "$look.png"
        $argsN=@('--nieves',$project,'--fracture-preview','broken','--no-fracture-fx','--torch','--eyes-stats','--capture',$png)
        if($look -eq 'cajas'){$argsN+='--fracture-boxes'}
        $trace=@(& $exe @argsN 2>&1 | Tee-Object "$png.log")
        if ($LASTEXITCODE -or ($trace -match 'Validation Error|VUID-|SYNC-HAZARD')) {
            $trace|Out-Host
            throw "Falló la captura $look"
        }
        $images[$look]=[Drawing.Bitmap]::new($png)
        $summary=$trace|Where-Object {[string]$_ -match 'nieves_fracture_preview'}|ConvertFrom-Json
        $eyes=$trace|Where-Object {[string]$_ -match 'nieves_eye_rule'}|ConvertFrom-Json
        if($summary.chipped -lt 1 -or ($look -eq 'cortes' -and $eyes.disabled -ne $summary.chipped*6) -or
            ($look -eq 'cajas' -and $eyes.disabled -ne 0)) {throw 'Las cajas originales no coinciden con las piezas cortadas.'}
        $summary|ConvertTo-Json -Compress|Write-Host
    }
    $a=$images.cortes; $b=$images.cajas
    if($a.Width -ne $b.Width -or $a.Height -ne $b.Height){throw 'Capturas incomparables.'}
    $changed=0
    for($y=[int]($a.Height*.39);$y -lt $a.Height*.65;$y+=2) {
        for($x=[int]($a.Width*.32);$x -lt $a.Width*.68;$x+=2) {
            $p=$a.GetPixel($x,$y); $q=$b.GetPixel($x,$y)
            if ([Math]::Abs($p.R-$q.R)+[Math]::Abs($p.G-$q.G)+[Math]::Abs($p.B-$q.B) -gt 28) {$changed++}
        }
    }
    if($changed -lt 200){throw "No se distingue la geometría: $changed muestras."}
    $walk=@(& $exe --nieves $project --fracture-check --mute --eyes-stats 2>&1 | Tee-Object (Join-Path $out 'paseo.log'))
    if($LASTEXITCODE -or ($walk -match 'Validation Error|VUID-|SYNC-HAZARD')){
        $walk|Out-Host
        throw 'El paseo con fracturas no pasó.'
    }
    $physical=$walk|Where-Object {[string]$_ -match 'nieves_fracture_check'}|ConvertFrom-Json
    if($physical.contacts -lt 1 -or $physical.end_m[1] -gt 6.0 -or $physical.push_changed_bonds){
        throw 'No se conservó la colisión o el empuje.'
    }
    [pscustomobject]@{changed_geometry_pixels=$changed;physical=$physical} |
        ConvertTo-Json -Depth 5 | Tee-Object (Join-Path $out 'resultado.json')
    Write-Host "Evidencia: $out"
}
finally {
    foreach($bitmap in $images.Values){$bitmap.Dispose()}
    $env:PLUSD_VK_VALIDATION=$prior
    $env:VK_LAYER_VALIDATE_SYNC=$priorSync
    Pop-Location
}
