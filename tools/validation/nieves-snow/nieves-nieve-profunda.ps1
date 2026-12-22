[CmdletBinding()]
param([switch]$SkipBuild, [switch]$Tour)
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
    $env:PLUSD_VK_VALIDATION='1'
    $env:VK_LAYER_VALIDATE_SYNC='1'
    $dir=Join-Path $root ('target/nieves-profunda/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $base=@('--nieves','projects/Test 3D World/Labs/Nieves')
    function Run-Checked($Name, [string[]]$Flags) {
        $run = @(& target/release/plusd-vulkan.exe @base @Flags 2>&1)
        $code = $LASTEXITCODE
        $run|Set-Content -LiteralPath (Join-Path $dir "$Name.log") -Encoding utf8
        if($code -or $run -match 'VUID-|Validation Error|SYNC-HAZARD'){$run|Out-Host;throw "Falló $Name"}
        $run|Where-Object{[string]$_ -match '^\{'}|ConvertFrom-Json
    }
    foreach($kind in 'solo-material','relieve-3d'){
        $png=Join-Path $dir "$kind.png"
        $flags=@('--weather-at','0','--snow-off','--deep-snow-shot','--capture',$png)
        if($kind -eq 'solo-material'){$flags+='--deep-snow-flat'}
        $rows=@(Run-Checked $kind $flags)
        $mesh=$rows|Where-Object type -eq nieves_deep_snow_mesh
        $shot=$rows|Where-Object type -eq nieves_deep_snow_shot
        if($mesh.vertices -ne 92853 -or $shot.steps -ne 9 -or $shot.geometry -ne ($kind -eq 'relieve-3d')){
            throw "Malla o pasos inesperados en $kind"
        }
        $shots[$kind]=[Drawing.Bitmap]::new($png)
    }
    $a=$shots['solo-material'];$b=$shots['relieve-3d']
    if($a.Size -ne $b.Size){throw 'Capturas con distintas resoluciones'}
    $metrics=[ordered]@{}
    foreach($area in 'huellas','cielo'){
        $r=if($area -eq 'huellas'){@(430,325,865,645)}else{@(610,12,687,52)}
        $n=0;$change=0;$largest=0
        for($y=[int]($r[1]*$a.Height/900);$y -lt $r[3]*$a.Height/900;$y+=3){
            for($x=[int]($r[0]*$a.Width/1600);$x -lt $r[2]*$a.Width/1600;$x+=3){
                $v=$a.GetPixel($x,$y);$w=$b.GetPixel($x,$y);$n++
                $delta=[Math]::Max([Math]::Abs($v.R-$w.R),[Math]::Max([Math]::Abs($v.G-$w.G),[Math]::Abs($v.B-$w.B)))
                if($delta -gt 12){$change++}
                $largest=[Math]::Max($largest,$delta)
            }
        }
        $metrics[$area]=@{samples=$n; changed=$change; largest=$largest}
    }
    if($metrics.huellas.changed -lt 250 -or $metrics.cielo.largest -gt 3){throw 'La diferencia no se concentró en las huellas'}
    if($Tour) {
        $tourRows=@(Run-Checked tour @('--deep-snow','--tour-check'))
        $tiles=@($tourRows|Where-Object type -eq nieves_deep_snow_mesh)
        $result=$tourRows|Where-Object type -eq nieves_walk_check
        if(($tiles.sector -join ',') -ne '0,1' -or $result.route -ne 'refuge_portal_tower' -or
            !$result.stored_prints -or $result.stored_prints[0] -le 16 -or $result.stored_prints[1] -le 0){
            throw 'No se verificó el reemplazo de cubierta entre sectores'
        }
        $metrics['tour']=$result
    }
    $metrics|ConvertTo-Json -Depth 6|Set-Content -LiteralPath (Join-Path $dir 'resumen.json') -Encoding utf8
    Write-Host ("Nueve huellas por captura; {0} muestras cambiaron en el suelo, cielo sin cambios apreciables." -f $metrics.huellas.changed)
    Write-Output $dir
}finally{
    foreach($shot in $shots.Values){$shot.Dispose()}
    Pop-Location
    $env:PLUSD_VK_VALIDATION=$prior
    $env:VK_LAYER_VALIDATE_SYNC=$sync
}
