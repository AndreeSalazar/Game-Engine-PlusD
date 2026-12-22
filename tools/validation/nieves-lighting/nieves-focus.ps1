[CmdletBinding()]
param([switch]$SkipBuild,[string]$Binary='target/release/plusd-vulkan.exe')
$ErrorActionPreference='Stop'
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$keys='PLUSD_VK_VALIDATION','VK_LAYER_VALIDATE_SYNC','PLUSD_COMPARAR_PASEO','PLUSD_VK_FRAMES'
$prior=@{}
foreach($key in $keys){$prior[$key]=[Environment]::GetEnvironmentVariable($key,'Process')}
Push-Location $root
try {
    if(!$SkipBuild){
        cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
        if($LASTEXITCODE){throw 'Vulkan no compila'}
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
    $env:PLUSD_COMPARAR_PASEO='1';$env:PLUSD_VK_FRAMES=$null
    $out=Join-Path $root ('target/nieves-focus/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $out
    Write-Host $out
    $reports=[ordered]@{}
    foreach($name in 'entry','desk','return','desk-flat','entry-flat','return-flat'){
        $view=$name -replace '-flat$',''
        $directed=$name -notlike '*-flat'
        $argsBase=@('--nieves','projects/Test 3D World/Labs/Nieves','--focus-shot',$view,
            '--solar-hour','22.2','--forecast','17','--weather-dynamic','--weather-at','86','--practical-flat','--storm-art-flat','--mute')
        if(!$directed){$argsBase+='--focus-flat'}
        $png=Join-Path $out "$name.png"
        for($attempt=1;$attempt -le 3;$attempt++){
            $capture=if($attempt -eq 1){$png}else{Join-Path $out "$name-$attempt.png"}
            $log=@(& $Binary @argsBase --capture $capture 2>&1)
            $code=$LASTEXITCODE
            $log | Set-Content -LiteralPath (Join-Path $out "$name.log")
            if($code -or $log -match 'Validation Error|SYNC-HAZARD|VUID-' -or !(Test-Path -LiteralPath $capture)){
                $log|Out-Host;throw "Fallo $name"
            }
            if($log -match 'Nieves captured 1600x900:'){
                if($attempt -gt 1){Copy-Item -LiteralPath $capture -Destination $png -Force}
                break
            }
            if($attempt -eq 3){throw "La ventana no conservó 1600x900: $name"}
        }
        $lines=$log|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json
        $focus=$lines|Where-Object type -eq nieves_focus
        $state=$lines|Where-Object type -eq nieves_night
        $run=$lines|Where-Object type -eq nieves_service
        if(!$focus -or $focus.view -ne $view -or $focus.directed -ne $directed -or
           $focus.inside -ne ($view -ne 'entry') -or $focus.farol -ne 1.0 -or
           !$state.door_open -or $state.bloom -or $state.storm -lt 0.35 -or
           [Math]::Abs($state.eye_ev+0.36) -gt 0.00001 -or !$run.online -or $run.crossings -ne 2){
            throw "Estado inesperado: $name"
        }
        $reports[$name]=@{focus=$focus;state=$state;frame_gap_p95_ms=$run.frame_gap_p95_ms}
    }
    Add-Type -AssemblyName System.Drawing
    function Value-At($Image,[int[]]$Region,[int]$Percentile){
        $samples=[Collections.Generic.List[double]]::new()
        for($y=$Region[1];$y -lt $Region[1]+$Region[3];$y++){
            for($x=$Region[0];$x -lt $Region[0]+$Region[2];$x++){
                $p=$Image.GetPixel($x,$y)
                $samples.Add($p.R*0.2126+$p.G*0.7152+$p.B*0.0722)
            }
        }
        $samples.Sort()
        $samples[[int](($samples.Count-1)*$Percentile/100)]
    }
    # Camera-stable regions for the receiver screen, work map and unlit side of
    # the rear wall. No color-difference threshold: these are gray levels.
    $regions=@{
        entry=@(@(753,456,24,12),@(789,473,32,9),@(593,406,42,22))
        desk=@(@(685,467,44,27),@(806,523,55,18),@(248,356,68,42))
        return=@(@(739,454,30,18),@(796,484,40,12),@(501,389,52,33))
    }
    $levels=[ordered]@{}
    foreach($view in 'entry','desk','return'){
        $direct=[Drawing.Bitmap]::new((Join-Path $out "$view.png"))
        $flat=[Drawing.Bitmap]::new((Join-Path $out "$view-flat.png"))
        try {
            $bounds=$regions[$view]
            $radio=Value-At $direct $bounds[0] 95
            $paper=Value-At $direct $bounds[1] 50
            $wall=Value-At $direct $bounds[2] 50
            $oldWall=Value-At $flat $bounds[2] 50
            $oldPaper=Value-At $flat $bounds[1] 50
            $levels[$view]=@{radio=$radio;paper=$paper;wall=$wall;old_wall=$oldWall;old_paper=$oldPaper}
            if($radio-$wall -lt 65 -or $oldWall-$wall -lt 6){
                throw ("No se sostiene el foco en gris: "+($levels|ConvertTo-Json -Compress))
            }
            if($view -eq 'desk' -and ($radio-$paper -lt 10 -or $oldPaper-$paper -lt 20)){
                throw ("El mapa sigue compitiendo con la radio: "+($levels|ConvertTo-Json -Compress))
            }
        } finally { $direct.Dispose();$flat.Dispose() }
    }
    [ordered]@{path=$out;results=$reports;gray_levels=$levels}|ConvertTo-Json -Depth 8|
        Tee-Object -FilePath (Join-Path $out 'resumen.json')
} finally {
    Pop-Location
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$prior[$key],'Process')}
}
