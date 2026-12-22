[CmdletBinding()]
param([switch]$UseExistingBuild, [string]$EvidenceDir, [switch]$DepthVertex, [switch]$SceneCull)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$exe=Join-Path $root 'target/debug/plusd-vulkan.exe'
$keys=@('PLUSD_VK_VALIDATION','PLUSD_SHADOW_VISIBILITY','PLUSD_SHADOW_STAGE','PLUSD_SHADOW_SWEEP','PLUSD_NO_LOCAL_SPOT_SHADOW','PLUSD_SHADOW_UNCULLED','PLUSD_SHADOW_DEPTH_VERTEX','PLUSD_SCENE_UNCULLED','PLUSD_GPU_TIMINGS','TEMP','TMP')
$old=@{}
foreach($key in $keys){$old[$key]=[Environment]::GetEnvironmentVariable($key,'Process')}
$afterVariant=if($DepthVertex){'depth'}else{'culled'}
if($DepthVertex -and $SceneCull){throw 'Choose one A/B variant.'}
$modes=if($SceneCull){@('night-color','day-color')}else{@('local-shadow','directional')}
Push-Location -LiteralPath $root
try{
    if($EvidenceDir){
        $captures=(Resolve-Path -LiteralPath $EvidenceDir).Path
    }else{
        $captures=Join-Path $root "No incluye/Sombras culling/regression-$([Guid]::NewGuid().ToString('N'))"
        if(!$UseExistingBuild){
            $env:TEMP=Join-Path $root 'target/beta-test-temp'
            New-Item -ItemType Directory -Force -Path $env:TEMP|Out-Null
            $env:TMP=$env:TEMP
            .\tools\plusd.ps1 -Offline
            if($LASTEXITCODE -ne 0){throw 'Native quality gate failed'}
            cargo build --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan
            if($LASTEXITCODE -ne 0){throw 'Native build failed'}
        }
        New-Item -ItemType Directory -Path $captures|Out-Null
        $env:PLUSD_VK_VALIDATION='1'
        $env:PLUSD_SHADOW_VISIBILITY=$null
        $env:PLUSD_SHADOW_SWEEP=$null
        $env:PLUSD_NO_LOCAL_SPOT_SHADOW=$null
        $env:PLUSD_GPU_TIMINGS=$null
        foreach($mode in $modes){
            $env:PLUSD_SHADOW_STAGE=if($SceneCull){$null}else{$mode}
            $hour=if($mode -in @('local-shadow','night-color')){'21.7'}else{'12'}
            foreach($variant in @('full',$afterVariant)){
                $env:PLUSD_SHADOW_UNCULLED=if(!$DepthVertex -and !$SceneCull -and $variant -eq 'full'){'1'}else{$null}
                $env:PLUSD_SHADOW_DEPTH_VERTEX=if($DepthVertex -and $variant -eq 'depth'){'1'}else{$null}
                $env:PLUSD_SCENE_UNCULLED=if($SceneCull -and $variant -eq 'full'){'1'}else{$null}
                & $exe --nieves 'projects/Test 3D World/Labs/Nieves' --practical-shot porch --solar-hour $hour --forecast 17 --weather-dynamic --weather-at 86 --mute --capture (Join-Path $captures "$mode-$variant.png") *> (Join-Path $captures "$mode-$variant.log")
                if($LASTEXITCODE -ne 0){throw "$mode-$variant capture failed"}
            }
        }
    }
    Add-Type -AssemblyName System.Drawing
    $result=@{}
    foreach($mode in $modes){
        foreach($variant in @('full',$afterVariant)){
            $log=Get-Content -LiteralPath (Join-Path $captures "$mode-$variant.log") -Raw
            if($log -match 'Vulkan validation|VUID-|Validation Error|Validation Warning'){throw "$mode-$variant validation diagnostic"}
        }
        $full=[Drawing.Bitmap]::new((Join-Path $captures "$mode-full.png"))
        $culled=[Drawing.Bitmap]::new((Join-Path $captures "$mode-$afterVariant.png"))
        try {
            foreach($im in @($full,$culled)){
                if($im.Width -ne 1600 -or $im.Height -ne 900){throw 'Unexpected fixed framebuffer size'}
            }
            # Entire facade and foreground contact shadows. Animated trees and
            # sky outside these regions are deliberately not asserted identical.
            $regions=@(@(250,300,1320,750),@(50,650,1450,899))
            $samples=0; $different=0; $differenceSum=0.0
            foreach($region in $regions){
                for($y=$region[1];$y -lt $region[3];$y+=4){
                    for($x=$region[0];$x -lt $region[2];$x+=4){
                        $samples++
                        $a=$full.GetPixel($x,$y);$b=$culled.GetPixel($x,$y)
                        if($a.ToArgb() -ne $b.ToArgb()){$different++}
                        $differenceSum+=([Math]::Abs([int]$a.R-[int]$b.R)+[Math]::Abs([int]$a.G-[int]$b.G)+[Math]::Abs([int]$a.B-[int]$b.B))/3.0
                    }
                }
            }
            $mean=$differenceSum/$samples
            $result[$mode]=@{samples=$samples;different=$different;mean_absolute_rgb=$mean}
            if($SceneCull){
                # Composed color includes animated snow and temporal history.
                # Allow sparse subpixel variations, not an altered silhouette.
                if($different/$samples -gt 0.002 -or $mean -gt 0.05){throw "$mode scene culling exceeded tolerance: different=$different mean=$mean"}
                "PASS: $mode, $different of $samples samples differ, mean absolute RGB $mean"
            }else{
                if($different -ne 0){throw "$mode caster variant changed $different of $samples samples"}
                "PASS: $mode, $samples facade/foreground samples identical A/B"
            }
        }finally{$full.Dispose();$culled.Dispose()}
    }
    $report=if($DepthVertex){'vertex-regression.json'}elseif($SceneCull){'scene-regression.json'}else{'culling-regression.json'}
    $result|ConvertTo-Json -Depth 3|Set-Content -LiteralPath (Join-Path $captures $report) -Encoding utf8
    "Captures: $captures"
}finally{
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$old[$key],'Process')}
    Pop-Location
}