[CmdletBinding()]
param([switch]$SkipBuild)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$validation=$env:PLUSD_VK_VALIDATION
$sync=$env:VK_LAYER_VALIDATE_SYNC
$replay=$env:PLUSD_COMPARAR_PASEO
$frames=$env:PLUSD_VK_FRAMES
$shots=@{}
Push-Location $root
try {
    if(!$SkipBuild){
        & cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
        if($LASTEXITCODE){throw 'No compiló Vulkan nativo'}
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1';$env:PLUSD_COMPARAR_PASEO='1';$env:PLUSD_VK_FRAMES=$null
    $project='projects/Test 3D World/Labs/Nieves'
    $manifest=Get-Content -Raw -LiteralPath (Join-Path $project 'ProjectSettings/LocalModels.json')|ConvertFrom-Json
    foreach($file in 'EntradaRocaFab.glb','EntradaNieveFab.glb'){
        $asset="Assets/Imported/Fab/$file"
        if($asset -notin $manifest.decorations.model -or !(Test-Path -LiteralPath (Join-Path $project $asset))){
            throw "No se ha preparado $file"
        }
    }
    $dir=Join-Path $root ('target/nieves-fab-entrada/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $base=@('--nieves','projects/Test 3D World/Labs/Nieves','--mute','--snow-off','--weather-at','0')
    foreach($stage in 'refugio-sin-fab','refugio-fab','interior-fab') {
        $fp=Join-Path $dir "$stage.png"
        $flags=if($stage -eq 'interior-fab'){@('--refuge-interior-check','--fab-local')}elseif($stage -eq 'refugio-fab'){@('--refuge-interior','--refuge-shot','--fab-local')}else{@('--refuge-interior','--refuge-shot')}
        $lines=@(& target/release/plusd-vulkan.exe @base @flags --capture $fp 2>&1)
        $code=$LASTEXITCODE
        $lines|Set-Content -LiteralPath (Join-Path $dir "$stage.log") -Encoding UTF8
        if($code -or $lines -match 'Validation Error|SYNC-HAZARD|VUID-' -or !(Test-Path -LiteralPath $fp)) {
            $lines|Out-Host;throw "Falló $stage"
        }
        if($stage -eq 'refugio-fab' -and !($lines -match '[2-9] local scans')){throw 'No se cargaron los escaneos locales'}
        if($stage -eq 'interior-fab'){
            $report=$lines|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json|Where-Object type -eq nieves_refugio_interior
            if(!$report.walked_inside -or !$report.door_blocked -or !$report.chest_open -or !$report.lantern_off_on){
                throw 'Los escaneos no pueden bloquear el recorrido interior'
            }
        } else {$shots[$stage]=[Drawing.Bitmap]::new($fp)}
    }
    $a=$shots['refugio-sin-fab'];$b=$shots['refugio-fab']
    if($a.Size -ne $b.Size){throw 'Tamaños distintos'}
    $changed=0
    for($y=[int]($a.Height*0.55);$y -lt $a.Height;$y+=3){
        for($x=0;$x -lt $a.Width;$x+=3){
            $u=$a.GetPixel($x,$y);$v=$b.GetPixel($x,$y)
            if([math]::Max([math]::Abs($u.R-$v.R),[math]::Max([math]::Abs($u.G-$v.G),[math]::Abs($u.B-$v.B))) -gt 7){$changed++}
        }
    }
    if($changed -lt 200){throw 'No es visible la decoración de la entrada'}
    [ordered]@{changed_ground_samples=$changed;interior=$report}|ConvertTo-Json -Depth 5|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
    Write-Output $dir
} finally {
    foreach($shot in $shots.Values){$shot.Dispose()}
    Pop-Location
    $env:PLUSD_VK_VALIDATION=$validation;$env:VK_LAYER_VALIDATE_SYNC=$sync
    $env:PLUSD_COMPARAR_PASEO=$replay;$env:PLUSD_VK_FRAMES=$frames
}
