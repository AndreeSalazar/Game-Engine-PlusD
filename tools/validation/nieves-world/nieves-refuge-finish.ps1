[CmdletBinding()]
param([switch]$SkipBuild)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$keys='PLUSD_VK_VALIDATION','VK_LAYER_VALIDATE_SYNC','PLUSD_COMPARAR_PASEO','PLUSD_VK_FRAMES'
$saved=@{}
foreach($k in $keys){$saved[$k]=[Environment]::GetEnvironmentVariable($k,'Process')}
Push-Location $root
try {
    if(!$SkipBuild){
        cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
        if($LASTEXITCODE){throw 'Vulkan no compila'}
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
    $env:PLUSD_COMPARAR_PASEO='1';$env:PLUSD_VK_FRAMES=$null
    $dir=Join-Path $root ('target/nieves-refuge-finish/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $summary=[ordered]@{}
    $previous=$null
    foreach($stage in 'baseline','detail','light','foliage','final'){
        $fn=Join-Path $dir "$stage.png"
        $lines=@(& target/release/plusd-vulkan.exe --nieves 'projects/Test 3D World/Labs/Nieves' --refuge-interior --fab-local --mute --snow-off --weather-at 0 --refuge-finish-shot --refuge-finish $stage --capture $fn 2>&1)
        $code=$LASTEXITCODE
        $lines|Set-Content -LiteralPath (Join-Path $dir "$stage.log")
        if($code -or $lines -match 'Validation Error|SYNC-HAZARD|VUID-' -or !(Test-Path -LiteralPath $fn)){
            $lines|Out-Host; throw "Fallo $stage"
        }
        $atlas=$lines|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json|Where-Object type -eq nieves_refuge_atlas
        if($stage -ne 'baseline' -and (!$atlas -or $atlas.hero_regions -ne 2 -or $atlas.atlas_bytes -ne 44728320)){
            $lines|Out-Host; throw 'No se aplicaron los dos bloques de detalle sin ampliar el atlas'
        }
        if($previous){
            $a=[Drawing.Bitmap]::new($previous)
            $b=[Drawing.Bitmap]::new($fn)
            try {
                $change=0;$clipA=0;$clipB=0
                for($y=0;$y -lt $a.Height;$y+=4){
                    for($x=0;$x -lt $a.Width;$x+=4){
                        $u=$a.GetPixel($x,$y);$v=$b.GetPixel($x,$y)
                        if([math]::Max([math]::Abs($u.R-$v.R),[math]::Max([math]::Abs($u.G-$v.G),[math]::Abs($u.B-$v.B))) -gt 4){$change++}
                        if([math]::Max($u.R,[math]::Max($u.G,$u.B)) -ge 254){$clipA++}
                        if([math]::Max($v.R,[math]::Max($v.G,$v.B)) -ge 254){$clipB++}
                    }
                }
                if($change -lt 45){throw "La etapa $stage no presenta un cambio visible ($change)"}
                $summary[$stage]=[ordered]@{changed_samples=$change;near_white_previous=$clipA;near_white_now=$clipB;atlas=$atlas}
            }finally{$a.Dispose();$b.Dispose()}
        }
        $previous=$fn
    }
    $summary|ConvertTo-Json -Depth 6|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
    $dir
}finally {
    Pop-Location
    foreach($k in $keys){[Environment]::SetEnvironmentVariable($k,$saved[$k],'Process')}
}
