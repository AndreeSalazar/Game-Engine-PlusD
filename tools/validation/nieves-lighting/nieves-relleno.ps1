[CmdletBinding()]
param([switch]$SkipBuild)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$validation=$env:PLUSD_VK_VALIDATION
$sync=$env:VK_LAYER_VALIDATE_SYNC
$shots=@{}
Push-Location $root
try {
    if(!$SkipBuild){
        & cargo build --offline --locked --release --no-default-features --features vulkan-preview --bin plusd-vulkan
        if($LASTEXITCODE){throw 'No compiló PlusD Vulkan'}
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1'
    $dir=Join-Path $root ('target/nieves-relleno/' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $base=@('--nieves','projects/Test 3D World/Labs/Nieves','--weather-at','0','--snow-off','--mute')
    $summary=[ordered]@{}
    foreach($site in 'open','sheltered'){
        $meta=@{}
        foreach($phase in 'fresh','partial','late','clean'){
            $t=switch($phase){ 'partial'{18} 'late'{64} default{0} }
            $name="$site-$phase"
            $png=Join-Path $dir "$name.png"
            $flags=@('--snow-burial-shot',[string]$t,'--snow-burial-close',$site,'--capture',$png)
            if($phase -eq 'clean'){$flags+='--snow-burial-clean'}
            $r=@(& target/release/plusd-vulkan.exe @base @flags 2>&1)
            $code=$LASTEXITCODE
            $r|Set-Content -LiteralPath (Join-Path $dir "$name.log") -Encoding utf8
            if($code -or $r -match 'VUID-|Validation Error|SYNC-HAZARD'){
                $r|Out-Host; throw "Falló $name"
            }
            $shots[$name]=[Drawing.Bitmap]::new($png)
            $meta[$phase]=$r|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json|
                Where-Object {$_.type -eq 'nieves_burial_probe' -and $_.name -eq $site}
        }
        $clean=$shots["$site-clean"]
        $signals=[ordered]@{}
        foreach($phase in 'fresh','partial','late'){
            $b=$shots["$site-$phase"]
            if($clean.Size -ne $b.Size){throw 'Tamaños distintos'}
            $count=0;$sum=0;$max=0
            for($y=[int](295*$b.Height/900);$y -lt 445*$b.Height/900;$y++){
                for($x=[int](725*$b.Width/1600);$x -lt 890*$b.Width/1600;$x++){
                    $u=$clean.GetPixel($x,$y);$v=$b.GetPixel($x,$y)
                    $d=[Math]::Max([Math]::Abs([int]$u.R-$v.R),[Math]::Max([Math]::Abs([int]$u.G-$v.G),[Math]::Abs([int]$u.B-$v.B)))
                    if($d -gt 3){$count++}
                    $max=[Math]::Max($max,$d);$sum+=$d
                }
            }
            $signals[$phase]=[ordered]@{changed_pixels=$count;delta_sum=$sum;peak_delta=$max;fill_m=$meta[$phase].fill_m}
        }
        $summary[$site]=$signals
        if($signals.fresh.changed_pixels -lt 800 -or $signals.partial.changed_pixels -lt 100 -or
            $signals.partial.delta_sum -ge $signals.fresh.delta_sum -or
            $signals.late.fill_m -le $signals.partial.fill_m){
            throw "No se midió relleno gradual: $site"
        }
    }
    $summary|ConvertTo-Json -Depth 7|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
    if($summary.open.late.changed_pixels -gt 10 -or $summary.sheltered.late.changed_pixels -lt 800 -or
        $summary.open.late.fill_m -lt 4*$summary.sheltered.late.fill_m){
        throw 'El claro no volvió a nieve intacta o la marca protegida desapareció'
    }
    Write-Output $dir
}finally{
    foreach($s in $shots.Values){$s.Dispose()}
    Pop-Location
    $env:PLUSD_VK_VALIDATION=$validation;$env:VK_LAYER_VALIDATE_SYNC=$sync
}
