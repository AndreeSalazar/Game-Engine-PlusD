[CmdletBinding()]
param([switch]$SkipBuild)
$ErrorActionPreference='Stop'
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$keys='PLUSD_VK_VALIDATION','VK_LAYER_VALIDATE_SYNC','PLUSD_COMPARAR_PASEO','PLUSD_VK_FRAMES'
$saved=@{}
foreach($key in $keys){$saved[$key]=[Environment]::GetEnvironmentVariable($key,'Process')}
Push-Location $root
try {
    if(!$SkipBuild){
        cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
        if($LASTEXITCODE){throw 'Vulkan no compila'}
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
    $env:PLUSD_COMPARAR_PASEO='1';$env:PLUSD_VK_FRAMES=$null
    Add-Type -AssemblyName System.Drawing
    $dir=Join-Path $root ('target/nieves-snow-mold/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $shapes=@{}
    foreach($label in 'sin-molde','aislados','semilla-17','semilla-83','repetir-17'){
        $png=Join-Path $dir "$label.png"
        $arg=@('--nieves','projects/Test 3D World/Labs/Nieves','--snow-mold-shot','--refuge-interior','--mute','--snow-off','--weather-at','0','--capture',$png)
        if($label -eq 'sin-molde'){$arg+='--snow-mold-off'}
        elseif($label -eq 'aislados'){$arg+=@('--snow-mold-islands','--snow-mold-seed','17')}
        else{$arg+=@('--snow-mold-seed',($label -split '-')[1])}
        $lines=@(& target/release/plusd-vulkan.exe @arg 2>&1)
        $code=$LASTEXITCODE
        $lines|Set-Content -LiteralPath (Join-Path $dir "$label.log")
        if($code -or $lines -match 'Validation Error|SYNC-HAZARD|VUID-' -or !(Test-Path -LiteralPath $png)){
            $lines|Out-Host;throw "Fallo $label"
        }
        $report=$lines|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json|Where-Object type -eq nieves_snow_mold
        if($label -eq 'sin-molde'){
            if($report){throw 'Se genero nieve en modo apagado'}
        }else{
            $banks=if($label -eq 'aislados'){0}else{1}
            if(!$report -or $report.deposits -lt 1 -or $report.connected_banks -ne $banks -or
               $report.triangles -gt 8400 -or $report.additional_texture_bytes -ne 0){
                $lines|Out-Host;throw "El molde no mantiene el presupuesto de $label"
            }
            $shapes[$label]=$report
        }
    }
    if($shapes['semilla-17'].shape_signature -ne $shapes['repetir-17'].shape_signature -or
       $shapes['semilla-17'].shape_signature -eq $shapes['semilla-83'].shape_signature){
        throw 'La forma no cambia o no se reproduce segun la semilla'
    }
    $a=[Drawing.Bitmap]::new((Join-Path $dir 'aislados.png'))
    $b=[Drawing.Bitmap]::new((Join-Path $dir 'semilla-17.png'))
    try {
        $changed=0
        for($y=[int]($a.Height*0.54);$y -lt $a.Height;$y+=3){
            for($x=0;$x -lt $a.Width;$x+=3){
                $p=$a.GetPixel($x,$y);$q=$b.GetPixel($x,$y)
                if([math]::Max([math]::Abs($p.R-$q.R),[math]::Max([math]::Abs($p.G-$q.G),[math]::Abs($p.B-$q.B))) -gt 6){$changed++}
            }
        }
        if($changed -lt 160){throw "Diferencia visual insuficiente ($changed)"}
        [ordered]@{changed_ground_samples=$changed;shapes=$shapes}|ConvertTo-Json -Depth 6|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
        $dir
    }finally{$a.Dispose();$b.Dispose()}
}finally{
    Pop-Location
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$saved[$key],'Process')}
}
