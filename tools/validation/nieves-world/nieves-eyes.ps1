[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$repo=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$project=Join-Path $repo 'projects/Test 3D World/Labs/Nieves'
$out=Join-Path $repo ('target/nieves-ojos/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$exe=Join-Path $repo 'target/release/plusd-vulkan.exe'
$null=New-Item -Type Directory $out
$prior=$env:PLUSD_VK_VALIDATION
$previousSync=$env:VK_LAYER_VALIDATE_SYNC
$images=@{}
function Snapshot([string]$name,[string[]]$opts) {
    $png=Join-Path $out "$name.png"
    $log=@(& $exe --nieves $project --fracture-preview intact --capture $png @opts 2>&1 | Tee-Object "$png.log")
    if ($LASTEXITCODE -or ($log -match 'Validation Error|VUID-') -or !(Test-Path -LiteralPath $png)) {
        $log | Out-Host
        throw "Falló la captura $name."
    }
    $images[$name]=[Drawing.Bitmap]::new($png)
    $log | Where-Object { [string]$_ -match 'nieves_eye_rule' } | ConvertFrom-Json
}
Push-Location $repo
try {
    & cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
    if ($LASTEXITCODE) { throw 'Falló el build Vulkan.' }
    $env:PLUSD_VK_VALIDATION='1'
    $env:VK_LAYER_VALIDATE_SYNC='1'
    $null=Snapshot 'control' @('--eyes-off')
    $front=Snapshot 'ojos' @('--eyes-stats')
    $behind=Snapshot 'espaldas' @('--eyes-stats','--capture-yaw','170')
    $null=Snapshot 'linterna' @('--eyes-stats','--torch')
    if ($front.visible -le 0 -or $front.back_facing -le 0 -or $front.occluded -le 0 -or
        ($front.visible+$front.back_facing+$front.outside+$front.occluded+$front.disabled) -ne $front.candidates -or
        $behind.visible -ne 0 -or $behind.outside -le 0) {
        throw 'Los contadores GPU no corresponden al comportamiento esperado.'
    }
    $control=$images['control']; $rule=$images['ojos']; $lamp=$images['linterna']
    $w=$rule.Width; $h=$rule.Height
    if (@($images.Values | Where-Object {$_.Width -ne $w -or $_.Height -ne $h}).Count) {
        throw 'Las capturas deben tener resolución idéntica.'
    }
    $n=0; $difference=0.0; $bright=0.0
    for ($y=[int]($h*0.43);$y -lt $h*0.64;$y+=2) {
        for ($x=[int]($w*0.315);$x -lt $w*0.68;$x+=2) {
            $a=$control.GetPixel($x,$y)
            $b=$rule.GetPixel($x,$y)
            $c=$lamp.GetPixel($x,$y)
            $difference+=([Math]::Abs($a.R-$b.R)+[Math]::Abs($a.G-$b.G)+[Math]::Abs($a.B-$b.B))/3.0
            $bright+=(($c.R-$b.R)+($c.G-$b.G)+($c.B-$b.B))/3.0
            $n++
        }
    }
    $result=[ordered]@{
        front=$front; behind=$behind; wall_samples=$n
        mean_color_delta=$difference/$n; mean_torch_gain=$bright/$n
    }
    $result | ConvertTo-Json -Depth 5 | Tee-Object (Join-Path $out 'ojos.json')
    if ($result.mean_color_delta -gt 1.2 -or $result.mean_torch_gain -lt 4.0) {
        throw 'La pared cambió indebidamente o la linterna no se notó.'
    }
    foreach ($mode in 'gpu','control'){
        $option=if($mode -eq 'gpu'){'--eyes-stats'} else {'--eyes-off'}
        $arguments=@('--nieves',$project,'--fracture-check','--weather-at','22','--mute',$option)
        $trace=@(& $exe @arguments 2>&1 |
            Tee-Object (Join-Path $out "paseo-$mode.log"))
        if($LASTEXITCODE -or ($trace -match 'Validation Error|VUID-')) {
            $trace|Out-Host
            throw "El recorrido no pasó en modo $mode"
        }
        $result[$mode]=($trace | Where-Object {[string]$_ -match 'nieves_fracture_check'} | ConvertFrom-Json)
    }
    if ($result.gpu.contacts -ne $result.control.contacts -or
        ($result.gpu.blocked_m -join ';') -ne ($result.control.blocked_m -join ';') -or
        ($result.gpu.end_m -join ';') -ne ($result.control.end_m -join ';')) {
        throw 'El descarte visual cambió el resultado físico.'
    }
    $result | ConvertTo-Json -Depth 5 | Tee-Object (Join-Path $out 'ojos.json')
    Write-Host "Evidencia: $out"
}
finally {
    foreach ($im in $images.Values) {$im.Dispose()}
    $env:PLUSD_VK_VALIDATION=$prior
    $env:VK_LAYER_VALIDATE_SYNC=$previousSync
    Pop-Location
}
