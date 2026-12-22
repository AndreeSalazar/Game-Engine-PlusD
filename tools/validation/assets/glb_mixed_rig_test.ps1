[CmdletBinding()]
param([switch]$UseExistingBuild)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$root = (Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$id = [Guid]::NewGuid().ToString('N')
$out = Join-Path $root "No incluye/mixed-rig-regression-$id"
$exe = Join-Path $root 'target/debug/plusd-vulkan.exe'
$fixture = Join-Path $root 'tests/fixtures/rigged-mixed-two-clips.glb'
$env:PLUSD_VK_VALIDATION = '1'
$env:TEMP = Join-Path $root 'target'
$env:TMP = $env:TEMP
Push-Location -LiteralPath $root
try {
    if (!$UseExistingBuild) {
        .\tools\plusd.ps1 -Offline
        if ($LASTEXITCODE -ne 0) { throw 'Native quality gate failed.' }
        cargo build --locked --offline --no-default-features --features vulkan-preview --bin plusd-vulkan
        if ($LASTEXITCODE -ne 0) { throw 'Native build failed.' }
    }
    New-Item -ItemType Directory -Path $out | Out-Null
    & $exe --visor-glb $fixture --capturas (Join-Path $out 'no-selection') *> (Join-Path $out 'no-selection.log')
    if ($LASTEXITCODE -eq 0 -or (Test-Path (Join-Path $out 'no-selection'))) {
        throw 'Multiple clips must require explicit selection before creating captures.'
    }
    & $exe --visor-glb $fixture --clip 'Unknown' --capturas (Join-Path $out 'invalid-selection') *> (Join-Path $out 'invalid-selection.log')
    if ($LASTEXITCODE -eq 0 -or (Test-Path (Join-Path $out 'invalid-selection'))) {
        throw 'Unknown clip must fail before creating captures.'
    }
    Add-Type -AssemblyName System.Drawing
    function Get-ColorCentroids([string]$path) {
        $image = [Drawing.Bitmap]::new($path)
        try {
            if ($image.Width -ne 1280 -or $image.Height -ne 720) { throw 'Unexpected framebuffer size.' }
            $stats = @{orange=@(0.,0.,0.);blue=@(0.,0.,0.);green=@(0.,0.,0.)}
            for($y=0;$y -lt $image.Height;$y+=4) {
                for($x=0;$x -lt $image.Width;$x+=4) {
                    $c=$image.GetPixel($x,$y)
                    $key=if($c.R -gt 200 -and $c.G -gt 80 -and $c.G -lt 180 -and $c.B -lt 60){'orange'}
                        elseif($c.B -gt 2*[int]$c.R -and $c.B -gt 2*[int]$c.G){'blue'}
                        elseif($c.G -gt 2*[int]$c.R -and $c.G -gt 2*[int]$c.B){'green'}
                        else {''}
                    if($key) {
                        $stats[$key][0]++; $stats[$key][1]+=$x; $stats[$key][2]+=$y
                    }
                }
            }
            $result=@{}
            foreach($key in $stats.Keys) {
                $a=$stats[$key]
                if($a[0] -lt 800){throw "Missing textured band: $key"}
                $result[$key]=@{count=$a[0];x=$a[1]/$a[0];y=$a[2]/$a[0]}
            }
            $result
        } finally { $image.Dispose() }
    }
    $results=@{}
    foreach ($name in @('Bend and shift','Lift')) {
        $folder=Join-Path $out $name.Replace(' ','-')
        $log=Join-Path $out ($name.Replace(' ','-')+'.log')
        & $exe --visor-glb $fixture --clip $name --capturas $folder 2>&1 | Tee-Object -FilePath $log
        if ($LASTEXITCODE -ne 0) { throw 'Native rig capture failed.' }
        if (Select-String -LiteralPath $log -Pattern '^Vulkan validation|VUID-' -Quiet) { throw 'Vulkan validation diagnostic.' }
        $report=Get-Content -LiteralPath (Join-Path $folder 'informe.json') -Raw | ConvertFrom-Json
        if($report.rig.clip -ne $name -or $report.rig.samples -ne 31 -or $report.texturas -ne 1 -or
           $report.rig.joints -ne 2 -or $report.triangulos -ne 4) { throw 'Unexpected rig report.' }
        $initial=Join-Path $folder 'rig-inicio.png'
        $middle=Join-Path $folder 'rig-mitad.png'
        $returned=Join-Path $folder 'rig-retorno.png'
        if((Get-FileHash -LiteralPath $initial).Hash -ne (Get-FileHash -LiteralPath $returned).Hash) {
            throw "Loop did not return exactly: $name"
        }
        $a=Get-ColorCentroids $initial; $b=Get-ColorCentroids $middle
        $delta=@{}
        foreach($key in $a.Keys) {
            $delta[$key]=@{dx=$b[$key].x-$a[$key].x;dy=$b[$key].y-$a[$key].y}
        }
        if($name -eq 'Bend and shift') {
            if($delta.orange.dx -gt -30 -or $delta.orange.dy -lt 60 -or $delta.blue.dx -lt 30 -or
               $delta.green.dx -lt 10 -or [Math]::Abs($delta.green.dy) -gt 10) {
                throw 'Mixed-weight colored strip did not bend as expected.'
            }
        } else {
            foreach($key in $delta.Keys) {
                if($delta[$key].dy -gt -100 -or [Math]::Abs($delta[$key].dx) -gt 8) {
                    throw 'Lift clip did not move all bands upward without horizontal motion.'
                }
            }
        }
        $results[$name]=@{initial=$a;middle=$b;delta=$delta;loop_png_equal=$true}
    }
    $results | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $out 'pixel-regression.json') -Encoding utf8
    "PASS: mixed weights and textured bands; both named clips return exactly. Captures: $out"
} finally { Pop-Location }
