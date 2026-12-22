# Verify that GPU flakes rotate with the world, not with the window.
[CmdletBinding()]
param()
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$repo=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$project=Join-Path $repo 'projects/Test 3D World/Labs/Nieves'
$target=Join-Path $repo 'target'
$out=Join-Path $target ('nieves-copos/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
$exe=Join-Path $target 'release/plusd-vulkan.exe'
$null=New-Item -ItemType Directory -Path $out
$priorValidation=$env:PLUSD_VK_VALIDATION
$angle=9
$shots=@{}
Push-Location $repo
try {
    & cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan --target-dir $target
    if ($LASTEXITCODE) { throw 'Falló el build de Nieves Vulkan.' }
    $env:PLUSD_VK_VALIDATION='1'
    foreach ($yaw in 0,$angle) {
        foreach ($control in 'con','sin') {
            $label="$yaw-$control"
            $png=Join-Path $out "$label.png"
            $flags=@('--nieves',$project,'--weather-at','22','--capture-yaw',"$yaw",'--capture',$png)
            if ($control -eq 'sin') { $flags+= '--snow-off' }
            $log=@(& $exe @flags 2>&1 | Tee-Object "$png.log")
            if ($LASTEXITCODE -ne 0 -or ($log -match 'Validation Error|VUID-')) {
                throw "Falló la captura $label"
            }
            $shots[$label]=[Drawing.Bitmap]::new($png)
        }
    }
    $w=$shots['0-con'].Width; $h=$shots['0-con'].Height
    if (@($shots.Values | Where-Object {$_.Width -ne $w -or $_.Height -ne $h}).Count) {
        throw 'Las cuatro capturas requieren el mismo tamaño.'
    }
    # Restrict to clear sky in the shared view, away from swaying branches.
    $xStart=[int]($w*0.25); $xEnd=[int]($w*0.57)
    $yStart=[int]($h*0.06); $yEnd=[int]($h*0.18)
    $left=[int]($w*0.22); $right=[int]($w*0.68)
    $top=[int]($h*0.02); $bottom=[int]($h*0.23)
    $a=$shots['0-con']; $noA=$shots['0-sin']
    $b=$shots["$angle-con"]; $noB=$shots["$angle-sin"]
    $mask=[byte[]]::new($w*$h)
    for ($y=$top;$y -lt $bottom;$y++) {
        for ($x=$left;$x -lt $right;$x++) {
            if (($b.GetPixel($x,$y).R - $noB.GetPixel($x,$y).R) -ge 9) {
                $mask[$y*$w+$x]=1
            }
        }
    }
    $focal=0.75*$h
    $pitch=0.1
    $c=[Math]::Cos($angle*[Math]::PI/180)
    $s=[Math]::Sin($angle*[Math]::PI/180)
    $cp=[Math]::Cos($pitch); $sp=[Math]::Sin($pitch)
    $tested=0; $warped=0; $fixed=0
    function Has-Flake([int] $x,[int] $y) {
        foreach ($dy in -2..2) {
            foreach ($dx in -2..2) {
                if ($mask[($y+$dy)*$w+$x+$dx]) { return $true }
            }
        }
        return $false
    }
    for ($y=$yStart;$y -lt $yEnd;$y++) {
        $v=($y+0.5-$h*0.5)/$focal
        for ($x=$xStart;$x -lt $xEnd;$x++) {
            if (($a.GetPixel($x,$y).R - $noA.GetPixel($x,$y).R) -lt 11) { continue }
            $u=($x+0.5-$w*0.5)/$focal
            # World ray at yaw=0, reprojected into yaw=9deg from the same eye.
            $ry=-$sp-$v*$cp; $rz=-$cp+$v*$sp
            $xp=$c*$u-$s*$rz
            $yp=-$s*$sp*$u+$cp*$ry-$c*$sp*$rz
            $z=-$s*$cp*$u-$sp*$ry-$c*$cp*$rz
            $tx=[int][Math]::Floor($w*0.5+$focal*$xp/$z)
            $ty=[int][Math]::Floor($h*0.5-$focal*$yp/$z)
            if ($tx -lt $left+3 -or $tx -ge $right-3 -or $ty -lt $top+3 -or $ty -ge $bottom-3) { continue }
            $tested++
            if (Has-Flake $tx $ty) { $warped++ }
            if (Has-Flake $x $y) { $fixed++ }
        }
    }
    [pscustomobject]@{
        yaw_deg=$angle; samples=$tested; reproyectados=$warped; fijos_en_pantalla=$fixed
    } | ConvertTo-Json -Compress | Tee-Object (Join-Path $out 'giro.json')
    if ($tested -lt 12 -or $warped -lt $tested*0.61 -or $warped -le $fixed*3) {
        throw 'Los copos no siguieron la reproyección de la cámara.'
    }
    Write-Host "Evidencia: $out"
}
finally {
    foreach ($bitmap in $shots.Values) { $bitmap.Dispose() }
    $env:PLUSD_VK_VALIDATION=$priorValidation
    Pop-Location
}
