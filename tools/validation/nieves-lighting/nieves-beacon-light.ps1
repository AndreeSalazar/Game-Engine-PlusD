[CmdletBinding()]
param([string]$Binary='target/release/plusd-vulkan.exe')
$ErrorActionPreference='Stop'
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$keys='PLUSD_VK_VALIDATION','VK_LAYER_VALIDATE_SYNC','PLUSD_COMPARAR_PASEO','PLUSD_VK_FRAMES'
$prior=@{}
foreach($key in $keys){$prior[$key]=[Environment]::GetEnvironmentVariable($key,'Process')}
Push-Location $root
try {
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
    $env:PLUSD_COMPARAR_PASEO='1';$env:PLUSD_VK_FRAMES=$null
    $out=Join-Path $root ('target/nieves-beacon-regression/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $out
    $png=Join-Path $out 'beacon.png'
    $log=@(& $Binary --nieves 'projects/Test 3D World/Labs/Nieves' --practical-shot beacon --solar-hour 21.7 --forecast 17 --weather-dynamic --weather-at 86 --mute --capture $png 2>&1)
    $code=$LASTEXITCODE
    $log|Set-Content -LiteralPath (Join-Path $out 'beacon.log')
    if($code -or $log -match 'Validation Error|SYNC-HAZARD|VUID-' -or !($log -match 'Nieves captured 1600x900:')){
        $log|Out-Host;throw 'Vulkan did not render the fixed beacon shot'
    }
    $states=$log|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json
    $service=$states|Where-Object type -eq nieves_service
    $night=$states|Where-Object type -eq nieves_night
    $shot=$states|Where-Object type -eq nieves_practical
    if(!$service.online -or $service.crossings -ne 2 -or $shot.view -ne 'beacon' -or
       !$shot.shaped -or $shot.sector -ne 0 -or $night.bloom -or $night.storm -lt 0.8 -or
       [Math]::Abs($night.eye_ev+0.32) -gt 0.00001){
        throw 'Unexpected scene state for the fixed beacon shot'
    }
    Add-Type -AssemblyName System.Drawing
    function Measure-Pixels([Drawing.Bitmap]$im,[int[]]$rect,[string]$kind) {
        $sum=0.0; $count=0
        for($y=$rect[1];$y -lt $rect[1]+$rect[3];$y++){
            for($x=$rect[0];$x -lt $rect[0]+$rect[2];$x++){
                $p=$im.GetPixel($x,$y)
                $sum+= switch($kind) {
                    'edge' { [Math]::Abs([int]$p.G-[int]$im.GetPixel($x+1,$y).G) }
                    'cyan' { 0.5*([int]$p.G+[int]$p.B)-[int]$p.R }
                    'warm' { [int]$p.R-[int]$p.B }
                }
                $count++
            }
        }
        $sum/$count
    }
    $im=[Drawing.Bitmap]::new($png)
    try {
        # Measure horizontal jumps around the post, but not its real silhouette.
        $m=[ordered]@{
            left_edge=(Measure-Pixels $im @(763,681,63,76) edge)
            right_edge=(Measure-Pixels $im @(890,675,62,94) edge)
            snow_cyan=(Measure-Pixels $im @(823,783,80,56) cyan)
            lamp_cyan=(Measure-Pixels $im @(839,468,48,20) cyan)
            porch_warm=(Measure-Pixels $im @(572,476,72,57) warm)
        }
        $m|ConvertTo-Json|Tee-Object -FilePath (Join-Path $out 'metrics.json')
        if($m.left_edge -gt 0.36 -or $m.right_edge -gt 0.39 -or
           $m.snow_cyan -lt 8 -or $m.snow_cyan -gt 27 -or $m.lamp_cyan -lt 31 -or
           $m.porch_warm -lt 50){
            throw "Beacon spill or edge regression in $png"
        }
    } finally {$im.Dispose()}
} finally {
    Pop-Location
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$prior[$key],'Process')}
}
