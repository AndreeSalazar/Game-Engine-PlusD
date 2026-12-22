[CmdletBinding()]
param([switch]$SkipBuild)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$keys='PLUSD_VK_VALIDATION','VK_LAYER_VALIDATE_SYNC','PLUSD_COMPARAR_PASEO','PLUSD_VK_FRAMES'
$previous=@{}
foreach($key in $keys){$previous[$key]=[Environment]::GetEnvironmentVariable($key,'Process')}
Push-Location $root
try {
    if(!$SkipBuild){
        cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
        if($LASTEXITCODE){throw 'Vulkan no compila'}
    }
    $env:PLUSD_VK_VALIDATION='1'; $env:VK_LAYER_VALIDATE_SYNC='1'
    $env:PLUSD_COMPARAR_PASEO='1'; $env:PLUSD_VK_FRAMES=$null
    $dir=Join-Path $root ('target/nieves-fab-contact/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $reports=@{}
    foreach($shot in 'trail','entry'){
        foreach($kind in 'antes','despues'){
            $png=Join-Path $dir "$shot-$kind.png"
            $params=@('--nieves','projects/Test 3D World/Labs/Nieves','--fab-contact-shot',$shot,'--refuge-interior','--mute','--snow-off','--weather-at','0','--capture',$png)
            if($kind -eq 'antes'){$params+='--fab-contact-classic'}
            $lines=@(& target/release/plusd-vulkan.exe @params 2>&1)
            $code=$LASTEXITCODE
            $lines|Set-Content -LiteralPath (Join-Path $dir "$shot-$kind.log")
            if($code -or $lines -match 'Validation Error|SYNC-HAZARD|VUID-' -or !(Test-Path -LiteralPath $png)){
                $lines|Out-Host; throw "Fallo $shot $kind"
            }
            $contact=$lines|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json|Where-Object type -eq 'nieves_fab_contact'
            if($kind -eq 'antes' -and $contact){throw 'Modo clasico genero un faldon'}
            if($kind -eq 'despues' -and (!$contact -or $contact.collar_triangles -lt 864 -or $contact.texture_bytes_added -ne 0)){
                $lines|Out-Host; throw 'No se generaron los faldones esperados'
            }
        }
        $before=[Drawing.Bitmap]::new((Join-Path $dir "$shot-antes.png"))
        $after=[Drawing.Bitmap]::new((Join-Path $dir "$shot-despues.png"))
        try {
            $samples=0
            for($y=[int]($before.Height*0.41);$y -lt [int]($before.Height*0.92);$y+=3){
                for($x=[int]($before.Width*0.2);$x -lt [int]($before.Width*0.8);$x+=3){
                    $a=$before.GetPixel($x,$y);$b=$after.GetPixel($x,$y)
                    if([math]::Max([math]::Abs($a.R-$b.R),[math]::Max([math]::Abs($a.G-$b.G),[math]::Abs($a.B-$b.B))) -gt 8){$samples++}
                }
            }
            if($samples -lt 220){throw "Diferencia visual insuficiente en $shot ($samples)"}
            $reports[$shot]=[ordered]@{changed_samples=$samples;collar=$contact}
        } finally {$before.Dispose();$after.Dispose()}
    }
    $reports|ConvertTo-Json -Depth 5|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
    $dir
} finally {
    Pop-Location
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$previous[$key],'Process')}
}
