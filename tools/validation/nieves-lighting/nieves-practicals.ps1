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
    $out=Join-Path $root ('target/nieves-practicals/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $out
    Write-Host $out
    $reports=[ordered]@{}
    foreach($name in 'porch','floor','floor-side','relay','porch-flat','floor-flat','floor-side-flat','relay-flat'){
        $view=$name -replace '-flat$',''
        $shaped=$name -notlike '*-flat'
        $argsBase=@('--nieves','projects/Test 3D World/Labs/Nieves','--practical-shot',$view,
            '--solar-hour','21.7','--forecast','17','--weather-dynamic','--weather-at','38','--mute')
        if(!$shaped){$argsBase+='--practical-flat'}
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
        $p=$lines|Where-Object type -eq nieves_practical
        $state=$lines|Where-Object type -eq nieves_night
        $run=$lines|Where-Object type -eq nieves_service
        if(!$p -or $p.view -ne $view -or $p.shaped -ne $shaped -or $p.sector -ne [int]($view -eq 'relay') -or
           $state.bloom -or [Math]::Abs($state.eye_ev+0.32) -gt 0.00001 -or !$run.online -or
           $run.crossings -ne (2-[int]($view -eq 'relay'))){
            throw "Estado inesperado: $name"
        }
        $reports[$name]=@{practical=$p;state=$state;frame_gap_p95_ms=$run.frame_gap_p95_ms}
    }
    Add-Type -AssemblyName System.Drawing
    function Mean-Channel($Image,[int[]]$Region,[string]$Channel) {
        $sum=0.0
        for($y=$Region[1];$y -lt $Region[1]+$Region[3];$y++){
            for($x=$Region[0];$x -lt $Region[0]+$Region[2];$x++){
                $sum+=$Image.GetPixel($x,$y).$Channel
            }
        }
        $sum/($Region[2]*$Region[3])
    }
    function Floor-Edge($Image,[int]$Top,[int]$End) {
        $peaks=foreach($x in 730,765,800,835,870){
            $peak=0
            for($y=$Top;$y -lt $End;$y++){
                $p=$Image.GetPixel($x,$y)
                $q=$Image.GetPixel($x,$y+1)
                $peak=[Math]::Max($peak,[int]$p.B-[int]$q.B)
            }
            $peak
        }
        ($peaks | Sort-Object)[2]
    }
    $metrics=[ordered]@{}
    foreach($view in 'porch','floor','floor-side','relay'){
        $a=[Drawing.Bitmap]::new((Join-Path $out "$view.png"))
        $b=[Drawing.Bitmap]::new((Join-Path $out "$view-flat.png"))
        try {
            if($view -eq 'porch'){
                $core=Mean-Channel $a @(680,309,22,13) 'R'
                $shade=Mean-Channel $a @(719,306,10,23) 'R'
                $oldShade=Mean-Channel $b @(719,306,10,23) 'R'
                $pane=Mean-Channel $a @(1092,426,55,34) 'R'
                $rim=Mean-Channel $a @(1176,506,34,22) 'R'
                $metrics[$view]=@{lamp=$core;trim=$shade;old_trim=$oldShade;pane=$pane;rim=$rim}
                if($core-$shade -lt 95 -or $oldShade-$shade -lt 75 -or $pane-$rim -lt 40){
                    throw "No se distingue la carcasa o el vidrio aún parece plano"
                }
            }elseif($view -eq 'relay'){
                $near=Mean-Channel $a @(767,527,90,49) 'G'
                $outer=Mean-Channel $a @(950,535,75,47) 'G'
                $oldNear=Mean-Channel $b @(767,527,90,49) 'G'
                $oldOuter=Mean-Channel $b @(950,535,75,47) 'G'
                $neutralR=Mean-Channel $a @(767,527,90,49) 'R'
                $metrics[$view]=@{green_center=$near;green_outer=$outer;old_center=$oldNear;old_outer=$oldOuter}
                if($near-$outer -lt ($oldNear-$oldOuter+5) -or $near-$neutralR -lt 35){
                    throw "La baliza perdió su color o no concentra su luz"
                }
            }else {
                $y=if($view -eq 'floor'){810}else{875}
                $end=if($view -eq 'floor'){835}else{898}
                $edge=Floor-Edge $a $y $end
                $oldEdge=Floor-Edge $b $y $end
                $metrics[$view]=@{blue_edge=$edge;old_blue_edge=$oldEdge}
                if($oldEdge -lt 15 -or $edge -gt $oldEdge*0.55){throw "Todavía se nota el recorte del piso: $view $edge/$oldEdge"}
            }
        }finally{$a.Dispose();$b.Dispose()}
    }
    [ordered]@{path=$out;results=$reports;image_checks=$metrics}|ConvertTo-Json -Depth 8|
        Tee-Object -FilePath (Join-Path $out 'resumen.json')
} finally {
    Pop-Location
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$prior[$key],'Process')}
}
