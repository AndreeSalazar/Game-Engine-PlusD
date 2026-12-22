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
    $out=Join-Path $root ('target/nieves-corner/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $out
    Write-Host $out
    $reports=[ordered]@{}
    foreach($shot in 'home','home-ref','cyan','cyan-ref','both','both-ref','side','side-ref'){
        $png=Join-Path $out "$shot.png"
        for($attempt=1;$attempt -le 3;$attempt++){
            $capture=if($attempt -eq 1){$png}else{Join-Path $out "$shot-$attempt.png"}
            $log=@(& $Binary --nieves 'projects/Test 3D World/Labs/Nieves' --corner-shot $shot --solar-hour 22.2 --forecast 17 --weather-at 0 --capture $capture --mute 2>&1)
            $code=$LASTEXITCODE
            $log | Set-Content -LiteralPath (Join-Path $out "$shot.log")
            if($code -or $log -match 'Validation Error|SYNC-HAZARD|VUID-' -or !(Test-Path -LiteralPath $capture)){
                $log | Out-Host;throw "Fallo $shot"
            }
            if($log -match 'Nieves captured 1600x900:'){
                if($attempt -gt 1){Copy-Item -LiteralPath $capture -Destination $png -Force}
                break
            }
            if($attempt -eq 3){throw "La ventana no conservó 1600x900: $shot"}
        }
        $lines=$log|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json
        $corner=$lines|Where-Object type -eq nieves_corner
        $state=$lines|Where-Object type -eq nieves_night
        $run=$lines|Where-Object type -eq nieves_service
        $offset=if($shot -like 'home*'){0.0}else{0.265}
        $warm=if($shot -like 'both*'){1.0}else{0.0}
        if(!$corner -or ([Math]::Abs($corner.offset_m-$offset) -gt 0.002) -or
           $corner.farol -ne $warm -or $corner.case_shadow -ne ($shot -notlike '*-ref') -or
           $corner.side -ne ($shot -like 'side*') -or
           $state.bloom -or $state.door_open -or !$run.online -or $run.crossings -ne 2){
            throw "Estado inesperado: $shot"
        }
        $reports[$shot]=@{corner=$corner;exposure=$state.eye_ev;frame_gap_p95_ms=$run.frame_gap_p95_ms}
    }
    Add-Type -AssemblyName System.Drawing
    $stats=[ordered]@{}
    foreach($shot in 'home','cyan','both','side'){
        if([Math]::Abs($reports[$shot].exposure-$reports["$shot-ref"].exposure) -gt 0.00001){
            throw "Exposición desigual: $shot"
        }
        $a=[Drawing.Bitmap]::new((Join-Path $out "$shot.png"))
        $b=[Drawing.Bitmap]::new((Join-Path $out "$shot-ref.png"))
        try {
            if($a.Width -ne 1600 -or $a.Height -ne 900){throw 'La geometría de la prueba requiere 1600x900'}
            $table=0;$wall=0;$warmSamples=0;$nearTable=@{};$nearWall=@{}
            $bounds=if($shot -eq 'side'){@(927,1060)}else{@(823,1008)}
            for($x=$bounds[0];$x -le $bounds[1];$x+=2){
                # Screen projection of the actual x=3.86, height=1.4075 m joint
                # for the two authored cameras; y less than seam is the wall.
                $seam=if($shot -eq 'side'){474.79+0.6693*($x-926.3)}else{468.68+0.19175*($x-822.15)}
                for($y=[int]($seam-120);$y -lt $seam+47;$y+=2){
                    $on=$a.GetPixel($x,$y);$ref=$b.GetPixel($x,$y)
                    $blue=[int]$ref.B-[int]$on.B
                    $red=[int]$ref.R-[int]$on.R
                    if($blue -ge 2){
                        if($y -lt $seam-2){$wall++;if($y -gt $seam-9){$nearWall[$x]=1}}
                        elseif($y -gt $seam+2){$table++;if($y -lt $seam+10){$nearTable[$x]=1}}
                    }
                    if($red-$blue -ge 3){$warmSamples++}
                }
            }
            $joined=@($nearTable.Keys | Where-Object {$nearWall.ContainsKey($_)}).Count
            $stats[$shot]=@{table=$table;wall=$wall;joined_columns=$joined;warm_samples=$warmSamples}
        } finally { $a.Dispose();$b.Dispose() }
    }
    if($stats.home.table -lt 120 -or $stats.home.joined_columns -gt 3 -or
       $stats.cyan.wall -lt 150 -or $stats.cyan.table -lt 25 -or $stats.cyan.joined_columns -lt 6 -or
       $stats.side.wall -lt 150 -or $stats.side.table -lt 85 -or $stats.side.joined_columns -lt 9 -or
       $stats.both.warm_samples -lt 120 -or $stats.cyan.warm_samples -gt 15){
        throw ("No coincide continuidad o separación de color: "+($stats|ConvertTo-Json -Depth 4 -Compress))
    }
    [ordered]@{path=$out;results=$reports;shadow_samples=$stats}|ConvertTo-Json -Depth 8|
        Tee-Object -FilePath (Join-Path $out 'resumen.json')
} finally {
    Pop-Location
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$prior[$key],'Process')}
}
