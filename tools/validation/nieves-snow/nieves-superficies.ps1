[CmdletBinding()]
param([switch]$SkipBuild,[switch]$Tour)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$validation=$env:PLUSD_VK_VALIDATION
$sync=$env:VK_LAYER_VALIDATE_SYNC
$shots=@{}
Push-Location $root
try {
    if(!$SkipBuild){
        & cargo build --offline --locked --release --no-default-features --features vulkan-preview --bin plusd-vulkan
        if($LASTEXITCODE){throw 'No compiló PlusD Vulkan'}
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
    $dir=Join-Path $root ('target/nieves-superficies/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $base=@('--nieves','projects/Test 3D World/Labs/Nieves')
    function Run-Nieves($name,[string[]]$flags) {
        $r=@(& target/release/plusd-vulkan.exe @base @flags 2>&1)
        $code=$LASTEXITCODE
        $r|Set-Content -LiteralPath (Join-Path $dir "$name.log") -Encoding utf8
        if($code -or $r -match 'VUID-|Validation Error|SYNC-HAZARD'){
            $r|Out-Host;throw "Falló $name"
        }
        $r|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json
    }

    $meta=@{}
    foreach($kind in 'powder','crust'){
        $file=Join-Path $dir "$kind.png"
        $rows=@(Run-Nieves $kind @('--weather-at','0','--snow-off','--mute','--deep-snow-shot',
            '--snow-surface',$kind,'--capture',$file))
        $row=$rows|Where-Object type -eq nieves_deep_snow_shot
        if($row.steps -ne 9 -or !$row.geometry){throw "Faltan las nueve pisadas de $kind"}
        $meta[$kind]=$row
        $shots[$kind]=[Drawing.Bitmap]::new($file)
    }
    if($meta.crust.hardness_at_seam -le $meta.powder.hardness_at_seam -or
        $meta.powder.powder_candidates_at_seam -ne 34 -or $meta.crust.powder_candidates_at_seam -ne 7){
        throw 'Las superficies no tienen respuestas distintas'
    }

    function Measure-SnowDelta([Drawing.Bitmap]$a,[Drawing.Bitmap]$b,[int[]]$box) {
        if($a.Size -ne $b.Size){throw 'Tamaños distintos'}
        $count=0
        for($y=[int]($box[1]*$a.Height/900);$y -lt $box[3]*$a.Height/900;$y+=2){
            for($x=[int]($box[0]*$a.Width/1600);$x -lt $box[2]*$a.Width/1600;$x+=2){
                $u=$a.GetPixel($x,$y);$v=$b.GetPixel($x,$y)
                $delta=[math]::Max([math]::Abs([int]$u.R-$v.R),[math]::Max([math]::Abs([int]$u.G-$v.G),[math]::Abs([int]$u.B-$v.B)))
                if($delta -gt 5){$count++}
            }
        }
        $count
    }
    $area=Measure-SnowDelta $shots.powder $shots.crust @(430,325,865,645)
    $control=Measure-SnowDelta $shots.powder $shots.crust @(990,55,1040,130)
    if($area -lt 250 -or $control -gt 3){throw "Diferencia de huellas inválida: $area / $control"}

    # Same gameplay PCM banks, no dependency on a speakers/headphones selection for the export.
    $wav=Join-Path $dir 'pasos-nieve-fresca-y-costra.wav'
    $audio=Run-Nieves foley @('--snow-foley-export',$wav)|Where-Object type -eq nieves_snow_foley
    $bytes=[IO.File]::ReadAllBytes($wav)
    if($audio.voices -ne 6 -or $bytes.Length -ne 44+4*$audio.frames -or [BitConverter]::ToInt32($bytes,24) -ne 24000){
        throw 'Export WAV incompleto'
    }
    function Attack([double]$start){
        $first=[int]($start*24000)
        $peak=0.0;$sum=0.0;$edge=0.0;$last=0.0
        for($i=$first;$i -lt $first+1320;$i++){
            $x=[double][BitConverter]::ToInt16($bytes,44+4*$i)
            $sum+=$x*$x;$edge+=($x-$last)*($x-$last)
            $last=$x;$peak=[Math]::Max($peak,[Math]::Abs($x))
        }
        if($sum -le 10000){throw 'Una pisada exportada salió muda'}
        [ordered]@{peak_pcm16=$peak;relative_edge_energy=$edge/$sum}
    }
    $a=Attack 0.0;$b=Attack 2.11
    if($b.relative_edge_energy -lt 1.4*$a.relative_edge_energy){throw 'No hay separación de transitorios'}
    $stats=[ordered]@{
        samples_over_5_at_prints=$area; samples_over_5_at_control=$control;
        marks_per_capture=9; powder_quad_candidates=34; crust_quad_candidates=7;
        pcm_powder=$a;pcm_crust=$b;wav_seconds=$audio.frames/$audio.rate;
    }
    if($Tour){
        $walk=Run-Nieves tour @('--deep-snow','--tour-check','--sound-check','--weather-at','0','--snow-off')|
            Where-Object type -eq nieves_walk_check
        if(!$walk -or !$walk.sound -or $walk.sound.stream_errors -ne 0 -or $walk.sound.dropped_voices -ne 0 -or
            $walk.sound.completed_voices -lt 150 -or $walk.snow_step_banks[0] -eq 0 -or $walk.snow_step_banks[2] -eq 0) {
            $walk|ConvertTo-Json -Depth 8|Out-Host
            throw 'La vuelta no verificó los bancos de nieve sobre el dispositivo de audio'
        }
        $stats.tour=$walk
    }
    $stats|ConvertTo-Json -Depth 8|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
    Write-Output $dir
}finally{
    foreach($s in $shots.Values){$s.Dispose()}
    Pop-Location
    $env:PLUSD_VK_VALIDATION=$validation;$env:VK_LAYER_VALIDATE_SYNC=$sync
}
