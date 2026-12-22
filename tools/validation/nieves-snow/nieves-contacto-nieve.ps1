[CmdletBinding()]
param([switch]$SkipBuild)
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
    $dir=Join-Path $root ('target/nieves-contacto/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    foreach($kind in 'antes','despues'){
        $png=Join-Path $dir "$kind.png"
        $flags=@('--nieves','projects/Test 3D World/Labs/Nieves','--weather-at','0','--snow-off','--capture-yaw','16','--capture',$png)
        if($kind -eq 'antes'){$flags+='--snow-contact-off'}
        $run=@(& target/release/plusd-vulkan.exe @flags 2>&1)
        $code=$LASTEXITCODE
        $run|Set-Content -LiteralPath (Join-Path $dir "$kind.log")
        if($code -or $run -match 'Validation Error|VUID-|SYNC-HAZARD' -or !(Test-Path -LiteralPath $png)){
            $run|Out-Host;throw "Falló la captura $kind"
        }
        $shots[$kind]=[Drawing.Bitmap]::new($png)
    }
    $a=$shots.antes;$b=$shots.despues
    if($a.Size -ne $b.Size -or $a.Width -lt 800 -or $a.Height -lt 450){ throw 'Tamaño inesperado' }
    $regions=[ordered]@{cielo=@(680,90,900,170);sendero=@(350,490,1220,850);raiz=@(1250,457,1390,522);refugio=@(455,294,750,451)}
    $stats=[ordered]@{}
    foreach($name in $regions.Keys){
        $g=$regions[$name]
        $x0=[int]($g[0]*$a.Width/1600);$x1=[int]($g[2]*$a.Width/1600)
        $y0=[int]($g[1]*$a.Height/900);$y1=[int]($g[3]*$a.Height/900)
        $n=0;$changed=0;$total=0.
        for($y=$y0;$y -lt $y1;$y+=4){for($x=$x0;$x -lt $x1;$x+=4){
            $v=$a.GetPixel($x,$y);$w=$b.GetPixel($x,$y)
            $d=[Math]::Abs(0.2126*($w.R-$v.R)+0.7152*($w.G-$v.G)+0.0722*($w.B-$v.B))
            $n++;$total+=$d
            if($d -gt 3){$changed++}
        }}
        $stats[$name]=@{samples=$n;fraction=$changed/$n;mean=$total/$n}
    }
    $stats|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $dir 'comparacion.json') -Encoding utf8
    if($stats.cielo.mean -gt 0.5 -or $stats.sendero.fraction -lt 0.25 -or
        $stats.raiz.fraction -lt 0.04 -or $stats.refugio.fraction -lt 0.05){
        $stats|ConvertTo-Json|Out-Host
        throw 'La mejora no se limitó al suelo y los elementos, o no fue visible'
    }
    Write-Host ("Cielo {0:P0} distinto; muestras de sendero {1:P0}, raíz {2:P0}, refugio {3:P0}." -f $stats.cielo.fraction,$stats.sendero.fraction,$stats.raiz.fraction,$stats.refugio.fraction)
    Write-Output $dir
}finally{
    foreach($shot in $shots.Values){$shot.Dispose()}
    Pop-Location
    $env:PLUSD_VK_VALIDATION=$prior
    $env:VK_LAYER_VALIDATE_SYNC=$sync
}
