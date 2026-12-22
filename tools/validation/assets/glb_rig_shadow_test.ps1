[CmdletBinding()]
param([switch]$UseExistingBuild)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$id=[Guid]::NewGuid().ToString('N')
$out=Join-Path $root "No incluye/rig-shadow-regression-$id"
$exe=Join-Path $root 'target/debug/plusd-vulkan.exe'
$opaque=Join-Path $root 'tests/fixtures/rigged-mixed-two-clips.glb'
$masked=Join-Path $root "target/rig-masked-$id.glb"
$env:PLUSD_VK_VALIDATION='1'
$env:TEMP=Join-Path $root 'target'
$env:TMP=$env:TEMP
Push-Location -LiteralPath $root
try {
    if(!$UseExistingBuild){
        .\tools\plusd.ps1 -Offline
        if($LASTEXITCODE -ne 0){throw 'Quality gate failed.'}
        cargo build --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan
        if($LASTEXITCODE -ne 0){throw 'Native build failed.'}
    }
    python -B tools/fixtures/make_glb_mixed_rig_fixture.py $masked --masked
    if($LASTEXITCODE -ne 0){throw 'Masked fixture generation failed.'}
    New-Item -ItemType Directory -Path $out | Out-Null
    $captures=@{}
    foreach($kind in @('opaque','masked')){
        $file=if($kind -eq 'opaque'){$opaque}else{$masked}
        $dir=Join-Path $out $kind
        $log=Join-Path $out "$kind.log"
        & $exe --visor-glb $file --clip 'Bend and shift' --capturas-sombra-rig $dir 2>&1 | Tee-Object -FilePath $log
        if($LASTEXITCODE -ne 0){throw "Capture failed: $kind"}
        if(Select-String -LiteralPath $log -Pattern '^Vulkan validation|VUID-' -Quiet){throw 'Vulkan validation diagnostic.'}
        $report=Get-Content -LiteralPath (Join-Path $dir 'informe.json') -Raw | ConvertFrom-Json
        $expected=if($kind -eq 'opaque'){0}else{1}
        if($report.rig.clip -ne 'Bend and shift' -or $report.partes_recortadas -ne $expected){throw 'Unexpected rig metadata.'}
        foreach($pass in @('sombra','luz')){
            if((Get-FileHash -LiteralPath (Join-Path $dir "$pass-inicio.png")).Hash -ne
               (Get-FileHash -LiteralPath (Join-Path $dir "$pass-retorno.png")).Hash){
                throw "Loop did not return exactly: $kind $pass"
            }
        }
        $captures[$kind]=$dir
    }
    Add-Type -AssemblyName System.Drawing
    $images=@{}
    try {
        foreach($kind in @('opaque','masked')){
            foreach($pass in @('sombra','luz')){
                foreach($phase in @('inicio','mitad')){
                    $k="$kind-$pass-$phase"
                    $images[$k]=[Drawing.Bitmap]::new((Join-Path $captures[$kind] "$pass-$phase.png"))
                    if($images[$k].Width -ne 1280 -or $images[$k].Height -ne 720){throw 'Unexpected framebuffer size.'}
                }
            }
        }
        $results=@{}
        foreach($phase in @('inicio','mitad')){
            $a=$images["opaque-sombra-$phase"]; $b=$images["masked-sombra-$phase"]
            $od=0;$md=0;$holes=0;$extra=0
            # Ground only: below both silhouettes in both poses.
            for($y=490;$y -le 675;$y+=2){
                for($x=530;$x -le 680;$x+=2){
                    $ar=$a.GetPixel($x,$y).R; $br=$b.GetPixel($x,$y).R
                    if($ar -lt 64){$od++;if($br -gt 220){$holes++}}
                    if($br -lt 64){$md++;if($ar -gt 220){$extra++}}
                }
            }
            if($od -lt 800 -or $md -lt 300 -or $holes -lt 300 -or $extra -ne 0 -or
               $md/$od -lt .25 -or $md/$od -gt .60){throw "Masked ground shadow regression: $phase opaque=$od mask=$md holes=$holes extra=$extra"}
            # Also verify the color pass cuts the moving textured strip.
            $colorOpaque=0;$colorMask=0
            for($y=190;$y -le 480;$y+=2){
                for($x=550;$x -le 750;$x+=2){
                    $c=$images["opaque-luz-$phase"].GetPixel($x,$y)
                    $range=[Math]::Max([int]$c.R,[Math]::Max([int]$c.G,[int]$c.B))-
                           [Math]::Min([int]$c.R,[Math]::Min([int]$c.G,[int]$c.B))
                    if($range -gt 100){$colorOpaque++}
                    $c=$images["masked-luz-$phase"].GetPixel($x,$y)
                    $range=[Math]::Max([int]$c.R,[Math]::Max([int]$c.G,[int]$c.B))-
                           [Math]::Min([int]$c.R,[Math]::Min([int]$c.G,[int]$c.B))
                    if($range -gt 100){$colorMask++}
                }
            }
            if($colorOpaque -lt 1500 -or $colorMask/$colorOpaque -lt .40 -or $colorMask/$colorOpaque -gt .65){
                throw "Masked color coverage regression: $phase."
            }
            $results[$phase]=@{opaque_dark=$od;masked_dark=$md;lit_holes=$holes;extra_dark=$extra;ratio=$md/$od;
                              opaque_color=$colorOpaque;masked_color=$colorMask;color_ratio=$colorMask/$colorOpaque}
        }
        $s0=$images['opaque-sombra-inicio'];$s1=$images['opaque-sombra-mitad']
        $l0=$images['opaque-luz-inicio'];$l1=$images['opaque-luz-mitad']
        $changed=0;$control=0;$lit=0;$dark=0;$litDelta=0.;$darkDelta=0.
        for($y=490;$y -le 675;$y+=2){
            for($x=530;$x -le 680;$x+=2){
                $ar=$s0.GetPixel($x,$y).R;$br=$s1.GetPixel($x,$y).R
                if([Math]::Abs([int]$ar-[int]$br) -gt 100){$changed++}
                $a=$l0.GetPixel($x,$y);$b=$l1.GetPixel($x,$y)
                $dl=.2126*([int]$b.R-[int]$a.R)+.7152*([int]$b.G-[int]$a.G)+.0722*([int]$b.B-[int]$a.B)
                if($ar -lt 64 -and $br -gt 220){$lit++;$litDelta+=$dl}
                elseif($ar -gt 220 -and $br -lt 64){$dark++;$darkDelta+=$dl}
            }
            # A separate unoccluded receiver control must remain unchanged.
            for($x=740;$x -le 850;$x+=2){
                if($s0.GetPixel($x,$y).ToArgb() -ne $s1.GetPixel($x,$y).ToArgb()){$control++}
            }
        }
        if($changed -lt 1000 -or $control -ne 0 -or $lit -lt 500 -or $dark -lt 150 -or
           $litDelta/$lit -lt 25 -or $darkDelta/$dark -gt -25){throw 'Dynamic shadow did not alter ground illumination as expected.'}
        $results.motion=@{changed=$changed;control_changed=$control;became_lit=$lit;became_dark=$dark;
                          mean_lit_increase=$litDelta/$lit;mean_dark_decrease=$darkDelta/$dark;loop_png_equal=$true}
        $results | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $out 'pixel-regression.json') -Encoding utf8
        "PASS: $changed moving shadow samples; $lit lit +$($litDelta/$lit), $dark dark $($darkDelta/$dark); masked holes verified in both poses."
    } finally { foreach($image in $images.Values){$image.Dispose()} }
    "Captures: $out"
} finally { Pop-Location }
