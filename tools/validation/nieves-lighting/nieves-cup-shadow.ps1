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
    $out=Join-Path $root ('target/nieves-cup/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $out
    Write-Host $out
    $reports=[ordered]@{}
    foreach($shot in 'home','home-control','moved','control','side','side-control'){
        $png=Join-Path $out "$shot.png"
        $log=@(& $Binary --nieves 'projects/Test 3D World/Labs/Nieves' --cup-shot $shot --solar-hour 22.2 --forecast 17 --weather-at 0 --capture $png --mute 2>&1)
        $code=$LASTEXITCODE
        $log | Set-Content -LiteralPath (Join-Path $out "$shot.log")
        if($code -or $log -match 'Validation Error|SYNC-HAZARD|VUID-' -or !(Test-Path -LiteralPath $png)){
            $log | Out-Host;throw "Fallo $shot"
        }
        $lines=$log|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json
        $cup=$lines|Where-Object type -eq nieves_cup
        $state=$lines|Where-Object type -eq nieves_night
        $run=$lines|Where-Object type -eq nieves_service
        $moved=$shot -notin 'home','home-control'
        $expected=if($moved){-0.46}else{0.0}
        if(!$cup -or ([Math]::Abs($cup.offset_m-$expected) -gt 0.002) -or $state.bloom -or
           $cup.moved -ne $moved -or $cup.area_shadow -ne ($shot -in 'home','moved','side') -or
           $cup.side -ne ($shot -like 'side*') -or $run.crossings -ne 2 -or !$run.online){
            throw "Estado inesperado: $shot"
        }
        $reports[$shot]=@{cup=$cup;exposure=$state.eye_ev;frame_gap_p95_ms=$run.frame_gap_p95_ms}
    }
    Add-Type -AssemblyName System.Drawing
    function Read-Shadow([string]$Lit,[string]$Control){
        if([Math]::Abs($reports[$Lit].exposure - $reports[$Control].exposure) -gt 0.003){
            throw "Exposición desigual: $Lit"
        }
        $a=[Drawing.Bitmap]::new((Join-Path $out "$Lit.png"))
        $b=[Drawing.Bitmap]::new((Join-Path $out "$Control.png"))
        try {
            $core=0;$soft=0;$far=0;$sumX=0.0;$peak=0
            for($y=30;$y -lt $a.Height;$y+=2){
                for($x=20;$x -lt $a.Width-20;$x+=2){
                    $p=$a.GetPixel($x,$y);$q=$b.GetPixel($x,$y)
                    $blue=[int]$q.B-[int]$p.B
                    if($blue -lt 3){continue}
                    if($y -gt 620){$far++;continue}
                    $sumX+=$x
                    $peak=[Math]::Max($peak,$blue)
                    if($blue -ge 9){$core++}else{$soft++}
                }
            }
            if($core -lt 18 -or $soft -lt 18 -or $far -gt 12){
                throw "Sombra o penumbra insuficiente ($Lit): contact=$core soft=$soft exterior=$far"
            }
            @{core_samples=$core;penumbra_samples=$soft;unrelated_samples=$far;blue_peak=$peak;screen_x=$sumX/($core+$soft)}
        }finally{$a.Dispose();$b.Dispose()}
    }
    $initial=Read-Shadow home home-control
    $moved=Read-Shadow moved control
    $side=Read-Shadow side side-control
    if($initial.screen_x - $moved.screen_x -lt 95){
        throw 'La sombra no siguió a la taza al moverse'
    }
    [ordered]@{path=$out;results=$reports;shadows=@{home=$initial;moved=$moved;side=$side}}|ConvertTo-Json -Depth 8|
        Tee-Object -FilePath (Join-Path $out 'resumen.json')
} finally {
    Pop-Location
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$prior[$key],'Process')}
}
