[CmdletBinding()]
param([switch]$SkipBuild)
$ErrorActionPreference='Stop'
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$keys='PLUSD_VK_VALIDATION','VK_LAYER_VALIDATE_SYNC','PLUSD_COMPARAR_PASEO','PLUSD_VK_FRAMES'
$saved=@{}
foreach($key in $keys){$saved[$key]=[Environment]::GetEnvironmentVariable($key,'Process')}
Push-Location $root
try{
    if(!$SkipBuild){
        cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
        if($LASTEXITCODE){throw 'No compila Vulkan nativo'}
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
    $env:PLUSD_COMPARAR_PASEO='1';$env:PLUSD_VK_FRAMES=$null
    $dir=Join-Path $root ('target/nieves-snow-steps/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $summary=[ordered]@{}
    foreach($tag in 'clasica','coordinada'){
        $png=Join-Path $dir "$tag.png"
        $wav=Join-Path $dir 'senda-y-polvo.wav'
        $params=@('--nieves','projects/Test 3D World/Labs/Nieves','--snow-step-shot','--refuge-interior','--mute','--snow-off','--weather-at','0','--capture',$png)
        if($tag -eq 'clasica'){$params+='--snow-step-classic'}else{$params+=@('--snow-step-audio',$wav)}
        $log=@(& target/release/plusd-vulkan.exe @params 2>&1)
        $code=$LASTEXITCODE
        $log|Set-Content -LiteralPath (Join-Path $dir "$tag.log")
        if($code -or $log -match 'Validation Error|SYNC-HAZARD|VUID-' -or !(Test-Path -LiteralPath $png)){ $log|Out-Host;throw "Fallo $tag" }
        $json=@($log|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json)
        $hard=@($json|Where-Object {$_.type -eq 'nieves_step_transition' -and $_.zone -eq 'packed'})
        $loose=@($json|Where-Object {$_.type -eq 'nieves_step_transition' -and $_.zone -eq 'powder'})
        if($hard.Count -ne 3 -or $loose.Count -ne 3){throw "Faltan pisadas: $tag"}
        $mesh=$json|Where-Object type -eq nieves_snow_mold
        $summary[$tag]=[ordered]@{packed=$hard;powder=$loose;mesh_triangles=$mesh.triangles;mesh_cpu_ms=$mesh.cpu_ms}
        if($tag -eq 'coordinada'){
            $wavLog=$json|Where-Object type -eq nieves_snow_landing_wav
            if(!$wavLog -or $wavLog.voices -lt 8 -or !(Test-Path -LiteralPath $wav)){ $log|Out-Host;throw 'La mezcla WAV no contiene las pisadas'}
            if(($loose.sink_m|Measure-Object -Minimum).Minimum -lt 0.030 -or
               ($hard.sink_m|Measure-Object -Maximum).Maximum -gt 0.014 -or
               $loose[-1].foley_mix[0] -lt 0.8 -or $hard[0].foley_mix[2] -lt 0.6 -or
               $loose[-1].powder_candidates -lt 2*$hard[0].powder_candidates -or
               $mesh.triangles -gt 36000){$log|Out-Host;throw 'La respuesta coordinada no paso el umbral'}
        }
    }
    if((Get-FileHash (Join-Path $dir 'clasica.png')).Hash -eq (Get-FileHash (Join-Path $dir 'coordinada.png')).Hash){throw 'La nueva huella no se ve'}
    $summary|ConvertTo-Json -Depth 6|Set-Content -LiteralPath (Join-Path $dir 'resumen.json')
    "senda m: "+($summary['coordinada'].packed.sink_m -join ', ')
    "polvo m: "+($summary['coordinada'].powder.sink_m -join ', ')
    $dir
}finally {
    Pop-Location
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$saved[$key],'Process')}
}
