[CmdletBinding()]
param([switch]$SkipBuild,[switch]$Drifts,[switch]$Banks)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$prior=$env:PLUSD_VK_VALIDATION
$sync=$env:VK_LAYER_VALIDATE_SYNC
$shots=@{}
$rows=@{}
Push-Location $root
try {
    if (!$SkipBuild) {
        & cargo build --offline --locked --release --no-default-features --features vulkan-preview --bin plusd-vulkan
        if ($LASTEXITCODE) { throw 'No compiló PlusD Vulkan' }
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
    $dir=Join-Path $root ('target/nieves-costura/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $terrain=@()
    if($Drifts){$terrain+='--snow-drifts'}
    if($Banks){$terrain+='--snow-banks'}
    foreach($kind in 'en-refugio','regreso'){
        $png=Join-Path $dir "$kind.png"
        $flag=if($kind -eq 'regreso'){'--deep-snow-roundtrip'}else{'--deep-snow-seam'}
        $run=@(& target/release/plusd-vulkan.exe --nieves 'projects/Test 3D World/Labs/Nieves' --weather-at 0 --snow-off @terrain $flag --capture $png 2>&1)
        $code=$LASTEXITCODE
        $run|Set-Content -LiteralPath (Join-Path $dir "$kind.log") -Encoding utf8
        if($code -or $run -match 'Validation Error|VUID-|SYNC-HAZARD' -or !(Test-Path -LiteralPath $png)){
            $run|Out-Host;throw "Falló la captura $kind"
        }
        $rows[$kind]=@($run|Where-Object{[string]$_ -match '^\{'}|ConvertFrom-Json)
        $shots[$kind]=[Drawing.Bitmap]::new($png)
    }
    $before=$rows['en-refugio']|Where-Object type -eq nieves_snow_seam_stamp
    $after=$rows['regreso']|Where-Object type -eq nieves_snow_seam_stamp
    $arrivals=@($rows['regreso']|Where-Object type -eq nieves_deep_snow_mesh)
    $packet=$rows['regreso']|Where-Object type -eq nieves_snow_return
    if(($arrivals.sector -join ',') -ne '0,1,0' -or
        @($arrivals|Where-Object {$_.tiles -ne 3 -or $_.shared_rows -ne 2 -or $_.triangles -ne 184320}).Count -ne 0 -or
        !$packet.same_print -or ($before.world_xz -join ',') -ne ($after.world_xz -join ',') -or $before.world_xz[1] -ne 21){
        throw 'No se recompusieron las mismas teselas y huella al volver'
    }
    if($Banks){
        $bankSectors=@($rows['regreso']|Where-Object type -eq nieves_snow_banks_mesh)
        if(($bankSectors.sector -join ',') -ne '0,1,0' -or
           @($bankSectors|Where-Object {$_.triangles -ne 3168 -or $_.texture_bytes -ne 0}).Count){
            throw 'El portal no reemplazó los montículos según el sector'
        }
    }
    $a=$shots['en-refugio'];$b=$shots['regreso']
    if($a.Size -ne $b.Size){throw 'Tamaños distintos'}
    $n=0;$changed=0;$max=0
    for($y=[int](230*$a.Height/900);$y -lt 330*$a.Height/900;$y++){
        for($x=[int](710*$a.Width/1600);$x -lt 845*$a.Width/1600;$x++){
            $u=$a.GetPixel($x,$y);$v=$b.GetPixel($x,$y);$n++
            $d=[math]::Max([math]::Abs($u.R-$v.R),[math]::Max([math]::Abs($u.G-$v.G),[math]::Abs($u.B-$v.B)))
            if($d -gt 3){$changed++}
            $max=[math]::Max($max,$d)
        }
    }
    $stats=[ordered]@{world_xz=$before.world_xz;sectors=$arrivals.sector;tiles=$arrivals[0].tiles;
        same_print=$packet.same_print;checked_pixels=$n;pixels_over_3=$changed;max_rgb_delta=$max}
    $stats|ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $dir 'resumen.json') -Encoding utf8
    if($changed -gt $n*0.01){throw 'La huella cambió al volver'}
    Write-Host ("Refugio → torre → refugio: una huella en la costura, {0} de {1} píxeles con diferencia superior a 3/255." -f $changed,$n)
    Write-Output $dir
} finally {
    foreach($shot in $shots.Values){$shot.Dispose()}
    Pop-Location
    $env:PLUSD_VK_VALIDATION=$prior;$env:VK_LAYER_VALIDATE_SYNC=$sync
}
