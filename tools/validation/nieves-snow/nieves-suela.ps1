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
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
    $dir=Join-Path $root ('target/nieves-suela/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    foreach($view in 'cenital','rasante'){
        foreach($style in 'antes','pulida'){
            $name="$view-$style";$png=Join-Path $dir "$name.png"
            $flags=@('--nieves','projects/Test 3D World/Labs/Nieves','--weather-at','0','--snow-off','--capture',$png)
            if($view -eq 'cenital'){$flags+='--deep-snow-overhead'}else{$flags+='--deep-snow-shot'}
            if($style -eq 'antes'){$flags+='--deep-snow-classic'}
            $run=@(& target/release/plusd-vulkan.exe @flags 2>&1)
            $code=$LASTEXITCODE
            $run|Set-Content -LiteralPath (Join-Path $dir "$name.log") -Encoding utf8
            $meta=$run|Where-Object { [string]$_ -match 'nieves_deep_snow_shot' }|ConvertFrom-Json
            $mesh=$run|Where-Object { [string]$_ -match 'nieves_deep_snow_mesh' }|ConvertFrom-Json
            if($code -or $run -match 'Validation Error|VUID-|SYNC-HAZARD' -or
                $meta.steps -ne 9 -or !$meta.geometry -or $meta.sole_polish -ne ($style -eq 'pulida') -or
                $meta.overhead -ne ($view -eq 'cenital') -or $mesh.vertices -ne 92853 -or
                !(Test-Path -LiteralPath $png)){ $run|Out-Host;throw "Falló $name" }
            $shots[$name]=[Drawing.Bitmap]::new($png)
        }
    }
    $result=[ordered]@{}
    foreach($view in 'cenital','rasante'){
        $a=$shots["$view-antes"];$b=$shots["$view-pulida"]
        if($a.Size -ne $b.Size){throw 'Tamaños distintos'}
        $g=if($view -eq 'cenital'){@(490,400,870,836)}else{@(460,350,835,630)}
        $changed=0;$samples=0
        for($y=[int]($g[1]*$a.Height/900);$y -lt $g[3]*$a.Height/900;$y+=4){
            for($x=[int]($g[0]*$a.Width/1600);$x -lt $g[2]*$a.Width/1600;$x+=4){
                $u=$a.GetPixel($x,$y);$v=$b.GetPixel($x,$y);$samples++
                if([Math]::Abs($u.B-$v.B) -gt 8){$changed++}
            }
        }
        if($changed -lt 140){throw "La huella no se distinguió en la toma $view"}
        $result[$view]=@{samples=$samples;changed=$changed}
    }
    $result|ConvertTo-Json|Set-Content -LiteralPath (Join-Path $dir 'resumen.json') -Encoding utf8
    Write-Host "Relieve pulido verificado en dos ángulos, con nueve pasos en cada captura."
    Write-Output $dir
}finally{
    foreach($shot in $shots.Values){$shot.Dispose()}
    Pop-Location
    $env:PLUSD_VK_VALIDATION=$prior
    $env:VK_LAYER_VALIDATE_SYNC=$sync
}
