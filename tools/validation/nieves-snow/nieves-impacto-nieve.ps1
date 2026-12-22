[CmdletBinding()]
param([switch]$SkipBuild,[switch]$Tour)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$prior=$env:PLUSD_VK_VALIDATION
$sync=$env:VK_LAYER_VALIDATE_SYNC
$shots=@{}
Push-Location $root
try {
    if (!$SkipBuild) {
        & cargo build --offline --locked --release --no-default-features --features vulkan-preview --bin plusd-vulkan
        if ($LASTEXITCODE) { throw 'No compiló PlusD Vulkan' }
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
    $dir=Join-Path $root ('target/nieves-impacto-nieve/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $base=@('--nieves','projects/Test 3D World/Labs/Nieves','--weather-at','0','--snow-off','--mute')
    function Run-Nieves($name,[string[]]$flags) {
        $run=@(& target/release/plusd-vulkan.exe @base @flags 2>&1)
        $code=$LASTEXITCODE
        $run|Set-Content -LiteralPath (Join-Path $dir "$name.log") -Encoding utf8
        if($code -or $run -match 'VUID-|Validation Error|SYNC-HAZARD') {
            $run|Out-Host; throw "Falló $name"
        }
        $run|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json
    }
    $cues=@{}
    foreach($mode in 'seam','impact-base','impact'){
        $png=Join-Path $dir "$mode.png"
        $r=@(Run-Nieves $mode @("--deep-snow-$mode",'--capture',$png))
        $cues[$mode]=$r|Where-Object type -eq nieves_snow_impact
        $shots[$mode]=[Drawing.Bitmap]::new($png)
    }
    $a=$cues['impact-base'];$b=$cues['impact']
    if(!$a -or !$b -or $a.aligned -or !$b.aligned -or ($a.xz -join ',') -ne ($b.xz -join ',') -or
        $a.seconds -ne $b.seconds -or ($a.sample -join ',') -ne ($b.sample -join ',')) {
        throw 'El contacto base y el de nieve no son comparables'
    }
    function Count-Diff([Drawing.Bitmap]$a,[Drawing.Bitmap]$b,[int[]]$rect){
        if($a.Size -ne $b.Size){throw 'Tamaños distintos'}
        $count=0;$peak=0
        for($y=[int]($rect[1]*$a.Height/900);$y -lt $rect[3]*$a.Height/900;$y++){
            for($x=[int]($rect[0]*$a.Width/1600);$x -lt $rect[2]*$a.Width/1600;$x++){
                $u=$a.GetPixel($x,$y);$v=$b.GetPixel($x,$y)
                $d=[math]::Max([math]::Abs($u.R-$v.R),[math]::Max([math]::Abs($u.G-$v.G),[math]::Abs($u.B-$v.B)))
                $peak=[math]::Max($peak,$d)
                if($d -gt 3){$count++}
            }
        }
        @{pixels_over_3=$count;max_channel_delta=$peak}
    }
    $rect=@(700,200,870,350)
    $summary=[ordered]@{
        from_terrain=(Count-Diff $shots['seam'] $shots['impact-base'] $rect)
        from_cover=(Count-Diff $shots['seam'] $shots['impact'] $rect)
        outside=(Count-Diff $shots['impact'] $shots['impact-base'] @(1060,330,1450,650))
        snow_sample=$b.sample
    }
    if($summary.from_cover.pixels_over_3 -lt 60 -or
        $summary.from_cover.pixels_over_3 -lt 3*$summary.from_terrain.pixels_over_3 -or
        $summary.outside.pixels_over_3 -gt 3) {
        $summary|ConvertTo-Json -Depth 6|Out-Host
        throw 'El polvo no se hizo visible de forma localizada'
    }
    $modes=@{}
    foreach($mode in 'wall-base','wall-cover'){
        $png=Join-Path $dir "$mode.png"
        $flags=@('--collapse-demo','--fracture-seed','21','--fracture-power','5.5','--fracture-hit','center',
            '--fracture-frame','42','--capture',$png)
        if($mode -eq 'wall-cover'){$flags+='--deep-snow'}
        $r=@(Run-Nieves $mode $flags)
        $modes[$mode]=@{contact=($r|Where-Object type -eq nieves_rubble_snow_impact);
            physics=($r|Where-Object {$_.PSObject.Properties['pieces'] -and $_.PSObject.Properties['snow_marks']})}
    }
    if (!$modes['wall-base'].contact -or !$modes['wall-cover'].contact.aligned -or
        $modes['wall-base'].contact.aligned -or
        ($modes['wall-cover'].contact.base_origin -join ',') -ne ($modes['wall-base'].contact.base_origin -join ',') -or
        !$modes['wall-cover'].physics -or
        ($modes['wall-cover'].physics|ConvertTo-Json -Depth 12 -Compress) -ne
        ($modes['wall-base'].physics|ConvertTo-Json -Depth 12 -Compress)) {
        throw 'No se verificó el anclaje de escombros o cambiaron los datos de física'
    }
    $summary.rubble=$modes['wall-cover'].contact
    if($Tour){
        $walk=Run-Nieves tour @('--deep-snow','--tour-check')|Where-Object type -eq nieves_walk_check
        if(!$walk -or @($walk.snow_boot_puffs | Where-Object {$_ -gt 0}).Count -ne 2) {
            throw 'La caminata no produjo polvo de botas en ambos sectores'
        }
        $summary.tour=$walk
    }
    $summary|ConvertTo-Json -Depth 10|Set-Content -LiteralPath (Join-Path $dir 'resumen.json') -Encoding utf8
    $summary|ConvertTo-Json -Depth 5
    Write-Output $dir
}finally{
    foreach ($shot in $shots.Values){$shot.Dispose()}
    Pop-Location
    $env:PLUSD_VK_VALIDATION=$prior;$env:VK_LAYER_VALIDATE_SYNC=$sync
}
