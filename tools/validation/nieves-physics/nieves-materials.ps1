[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$repo=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$project=Join-Path $repo 'projects/Test 3D World/Labs/Nieves'
$target=Join-Path $repo 'target'
$out=Join-Path $target ('nieves-materiales/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$exe=Join-Path $target 'release/plusd-vulkan.exe'
$null=New-Item -Type Directory $out
$v=$env:PLUSD_VK_VALIDATION
$s=$env:VK_LAYER_VALIDATE_SYNC
$images=@{}
Push-Location $repo
try {
    & cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
    if ($LASTEXITCODE) {throw 'Falló el build de Nieves Vulkan.'}
    $env:PLUSD_VK_VALIDATION='1'
    $env:VK_LAYER_VALIDATE_SYNC='1'
    foreach ($mode in 'polvo','control') {
        $png=Join-Path $out "$mode.png"
        $flags=@('--nieves',$project,'--fracture-preview','impact','--capture',$png)
        if ($mode -eq 'control') {$flags+='--no-fracture-fx'}
        $log=@(& $exe @flags 2>&1|Tee-Object "$png.log")
        if ($LASTEXITCODE -or ($log -match 'Validation Error|VUID-|SYNC-HAZARD')) {
            $log|Out-Host
            throw "Falló la captura $mode"
        }
        $images[$mode]=[Drawing.Bitmap]::new($png)
    }
    $a=$images.polvo
    $b=$images.control
    if ($a.Width -ne $b.Width -or $a.Height -ne $b.Height){throw 'Las capturas no son comparables'}
    $changed=0
    for ($y=[int]($a.Height*.35);$y -lt $a.Height*.74;$y+=2) {
        for ($x=[int]($a.Width*.36);$x -lt $a.Width*.61;$x+=2) {
            $p=$a.GetPixel($x,$y); $q=$b.GetPixel($x,$y)
            if ([Math]::Abs($p.R-$q.R)+[Math]::Abs($p.G-$q.G)+[Math]::Abs($p.B-$q.B) -gt 13) {$changed++}
        }
    }
    if($changed -lt 24){throw "Polvo no visible en la zona de impacto; muestras: $changed"}
    $log=@(& $exe --nieves $project --fracture-check --weather-at 22 --mute --eyes-stats 2>&1|Tee-Object (Join-Path $out 'empuje-fractura.log'))
    if ($LASTEXITCODE -or ($log -match 'Validation Error|VUID-|SYNC-HAZARD')) {
        $log|Out-Host
        throw 'Falló el recorrido de interacción'
    }
    $result=$log|Where-Object {[string]$_ -match 'nieves_fracture_check'}|ConvertFrom-Json
    if($result.push_m -lt 0.25 -or $result.push_changed_bonds -or $result.fracture_fx -ne 'BrickDust'){
        throw 'No se separó el empuje del evento de rotura.'
    }
    [pscustomobject]@{dust_pixels=$changed;physics=$result} | ConvertTo-Json -Depth 5 | Tee-Object (Join-Path $out 'resultado.json')
    Write-Host "Evidencia: $out"
}
finally {
    foreach ($bitmap in $images.Values){$bitmap.Dispose()}
    $env:PLUSD_VK_VALIDATION=$v
    $env:VK_LAYER_VALIDATE_SYNC=$s
    Pop-Location
}
