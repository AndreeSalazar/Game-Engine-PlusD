[CmdletBinding()]
param([switch]$UseExistingBuild, [switch]$DebugBinary)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$id = [Guid]::NewGuid().ToString('N')
$fixture = Join-Path $root "target/swrt-$id.glb"
$rt = Join-Path $root "No incluye/swrt-$id"
$ssr = Join-Path $root "No incluye/swrt-control-$id"
if ($DebugBinary -and !$UseExistingBuild) { throw 'DebugBinary requires -UseExistingBuild after tools/plusd.ps1 -Run.' }
$profile = if ($DebugBinary) { 'debug' } else { 'release' }
$exe = Join-Path $root "target/$profile/plusd-vulkan.exe"
if ($UseExistingBuild) { Write-Output "Testing $exe · $((Get-FileHash -LiteralPath $exe).Hash)" }
$oldValidation = $env:PLUSD_VK_VALIDATION
Push-Location -LiteralPath $root
try {
    $env:PLUSD_VK_VALIDATION = '1'
    if (!$UseExistingBuild) {
        .\tools\plusd.cmd -Offline -Backend ash
        if ($LASTEXITCODE) { throw 'Quality gate failed.' }
        cargo build --release --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan
        if ($LASTEXITCODE) { throw 'Native build failed.' }
    }
    python -B tools/fixtures/make_glb_ssr_fixture.py $fixture --occluded
    if ($LASTEXITCODE) { throw 'Fixture generation failed.' }
    if ((Get-FileHash -LiteralPath $fixture).Hash -ne (Get-FileHash -LiteralPath (Join-Path $root 'tests/fixtures/static-rt-occluded.glb')).Hash) { throw 'Fixture differs from versioned reference.' }
    foreach ($mode in @(@('--capturas-rt',$rt),@('--capturas-ssr',$ssr))) {
        $log = Join-Path $root "target/swrt-$id-$($mode[0]).log"
        & $exe --visor-glb $fixture $mode[0] $mode[1] 2>&1 | Tee-Object -FilePath $log
        if ($LASTEXITCODE) { throw 'GPU capture failed.' }
        if (Select-String -LiteralPath $log -Pattern '^Vulkan validation|VUID-' -Quiet) {
            throw 'Vulkan validation diagnostic.'
        }
    }
    if ((Get-FileHash -LiteralPath (Join-Path $rt 'rt-raster.png')).Hash -ne
        (Get-FileHash -LiteralPath (Join-Path $rt 'rt-retorno.png')).Hash) {
        throw 'Raster return must be identical.'
    }
    if ((Get-FileHash -LiteralPath (Join-Path $rt 'rt-raster.png')).Hash -ne (Get-FileHash -LiteralPath (Join-Path $ssr 'ssr-base.png')).Hash) { throw 'Raster route differs from the ordinary pipeline.' }
    Add-Type -AssemblyName System.Drawing
    $bitmaps = [Collections.Generic.List[Drawing.Bitmap]]::new()
    function Open-Frame($dir,$name) {
        $b = [Drawing.Bitmap]::new((Join-Path $dir $name))
        $bitmaps.Add($b)
        if ($b.Width -ne 1280 -or $b.Height -ne 720) { throw 'Unexpected framebuffer size.' }
        return $b
    }
    try {
        $base = Open-Frame $rt 'rt-raster.png'
        $shadow = Open-Frame $rt 'rt-sombra.png'
        $refl = Open-Frame $rt 'rt-reflejo.png'
        $hits = Open-Frame $rt 'rt-hits.png'
        $both = Open-Frame $rt 'rt-hibrido.png'
        $ssrBase = Open-Frame $ssr 'ssr-base.png'
        $ssrRefl = Open-Frame $ssr 'ssr-preview.png'
        $conf = Open-Frame $ssr 'ssr-confidence.png'
        $n=0; $redHit=0; $screenMiss=0; $redRaise=0; $ssrSame=0; $baseSame=0; $bothSame=0
        $blue=0; $blueN=0; $matte=0; $same=0; $shadowChange=0; $shadowDark=0
        # Camera sees blue panel obscuring red card. On polished metal the
        # triangle BVH must still find red where SSR has no visible hit.
        for($y=410;$y -le 460;$y+=2) { for($x=515;$x -le 610;$x+=2) {
            $n++; $a=$base.GetPixel($x,$y); $b=$refl.GetPixel($x,$y)
            $h=$hits.GetPixel($x,$y); $c=$conf.GetPixel($x,$y); $s=$ssrRefl.GetPixel($x,$y)
            $a2=$ssrBase.GetPixel($x,$y)
            if($h.R -gt 180 -and $h.G -lt 70 -and $h.B -lt 70){$redHit++}
            if($c.R -le 15){$screenMiss++}
            if($s.ToArgb() -eq $a2.ToArgb()){$ssrSame++}
            if($a.ToArgb() -eq $a2.ToArgb()){$baseSame++}
            if($b.ToArgb() -eq $both.GetPixel($x,$y).ToArgb()){$bothSame++}
            $redRaise += [int]$b.R-[int]$a.R
        }}
        for($y=490;$y -le 540;$y+=2) { for($x=515;$x -le 610;$x+=2) {
            $blueN++; $h=$hits.GetPixel($x,$y)
            if($h.B -gt 180 -and $h.R -lt 70){$blue++}
        }}
        for($y=410;$y -le 460;$y+=2) { for($x=680;$x -le 760;$x+=2) {
            $matte++
            if($base.GetPixel($x,$y).ToArgb() -eq $refl.GetPixel($x,$y).ToArgb()){$same++}
        }}
        for($y=370;$y -le 405;$y+=2) { for($x=660;$x -le 778;$x+=2) {
            $a=$base.GetPixel($x,$y); $b=$shadow.GetPixel($x,$y)
            if($a.ToArgb() -ne $b.ToArgb()){$shadowChange++; $shadowDark += [int]$a.R-[int]$b.R}
        }}
        $result=@{hidden_samples=$n;red_hits=$redHit;screen_miss=$screenMiss;ssr_same=$ssrSame;
            base_same=$baseSame;mean_red_rise=$redRaise/$n;hybrid_same=$bothSame;blue_hits=$blue;
            blue_samples=$blueN;matte_samples=$matte;matte_same=$same;shadow_changed=$shadowChange;
            mean_shadow_dark=$shadowDark/[Math]::Max(1,$shadowChange);raster_return='identical'}
        $result | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $rt 'pixel-regression.json') -Encoding utf8
        if($redHit -ne $n -or $screenMiss -ne $n -or $ssrSame -ne $n -or $baseSame -ne $n -or
           $redRaise/$n -lt 80 -or $bothSame -ne $n -or $blue -ne $blueN -or $same -ne $matte -or
           $shadowChange -lt 300 -or $result.mean_shadow_dark -lt 20) {
            throw "Software RT pixel regression failed: $($result|ConvertTo-Json -Compress)"
        }
        "PASS: $n hidden red samples missed by SSR, $blue nearest blue hits; $matte matte unchanged; $shadowChange shadow samples."
        $result | ConvertTo-Json
    } finally { foreach($b in $bitmaps) { $b.Dispose() } }
    "RT: $rt"
    "SSR: $ssr"
    "Fixture: $fixture"
} finally {
    $env:PLUSD_VK_VALIDATION = $oldValidation
    Pop-Location
}
