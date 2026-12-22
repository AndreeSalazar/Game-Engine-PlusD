[CmdletBinding()]
param([switch]$SkipBuild,[string]$Binary='target/release/plusd-vulkan.exe')
$ErrorActionPreference='Stop'
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$keys='PLUSD_VK_VALIDATION','VK_LAYER_VALIDATE_SYNC','PLUSD_COMPARAR_PASEO','PLUSD_VK_FRAMES'
$prior=@{}
foreach($key in $keys){$prior[$key]=[Environment]::GetEnvironmentVariable($key,'Process')}
Push-Location $root
try{
    if(!$SkipBuild){
        cargo build --release --offline --locked --no-default-features --features vulkan-preview --bin plusd-vulkan
        if($LASTEXITCODE){throw 'Vulkan no compila'}
    }
    $env:PLUSD_VK_VALIDATION='1';$env:VK_LAYER_VALIDATE_SYNC='1';$env:PLUSD_COMPARAR_PASEO='1';$env:PLUSD_VK_FRAMES=$null
    $dir=Join-Path $root ('target/nieves-color-script/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
    $null=New-Item -ItemType Directory -Path $dir
    $base=@('--nieves','projects/Test 3D World/Labs/Nieves','--art-shot','--deep-snow','--fab-local',
        '--weather-dynamic','--ground-snow','--snow-drifts','--snow-banks','--snow-load','3','--forecast','17','--wind-scale','2.4','--mute')
    $reports=[ordered]@{}
    foreach($name in 'atardecer','noche','ventisca','neutro','materiales','detalle','interior','interior-base'){
        $hour=if($name -eq 'atardecer'){'17.55'}else{'22.2'}
        $weather=if($name -in 'ventisca','neutro'){'86'}else{'0'}
        $png=Join-Path $dir "$name.png"
        $launch=@($base)+'--solar-hour',$hour,'--weather-at',$weather,'--capture',$png
        if($name -in 'neutro','interior-base'){$launch+=@('--night-plain-art')}
        if($name -in 'interior','interior-base'){
            $launch[2]='--art-studio-shot'
            $launch+=@('--focus-flat','--practical-flat')
        }
        if($name -eq 'materiales'){$launch+=@('--art-surface-mask')}
        if($name -eq 'detalle'){$launch+=@('--art-close')}
        $log=@(& $Binary @launch 2>&1);$code=$LASTEXITCODE
        $log|Set-Content -LiteralPath (Join-Path $dir "$name.log")
        if($code -or $log -match 'Validation Error|SYNC-HAZARD|VUID-' -or !(Test-Path -LiteralPath $png)){
            $log|Out-Host;throw "Fallo $name"
        }
        $lines=$log|Where-Object {[string]$_ -match '^\{'}|ConvertFrom-Json
        $state=$lines|Where-Object type -eq nieves_night
        $run=$lines|Where-Object type -eq nieves_service
        if($state.door_open -ne ($name -notin 'interior','interior-base') -or $state.bloom -or $state.color_script -ne ($name -notin 'neutro','interior-base') -or
           $state.snow_mask -ne ($name -eq 'materiales') -or $run.crossings -ne 2){throw "Estado inesperado: $name"}
        $reports[$name]=@{state=$state;frame_gap_p95_ms=$run.frame_gap_p95_ms}
    }
    Add-Type -AssemblyName System.Drawing
    $sheet=[Drawing.Bitmap]::new(1440,575)
    $draw=[Drawing.Graphics]::FromImage($sheet)
    $font=[Drawing.Font]::new('Segoe UI',13)
    try{
        $draw.Clear([Drawing.Color]::FromArgb(21,24,33))
        $attr=[Drawing.Imaging.ImageAttributes]::new()
        $matrix=[Drawing.Imaging.ColorMatrix]::new()
        $matrix.Matrix00=$matrix.Matrix01=$matrix.Matrix02=0.2126
        $matrix.Matrix10=$matrix.Matrix11=$matrix.Matrix12=0.7152
        $matrix.Matrix20=$matrix.Matrix21=$matrix.Matrix22=0.0722
        $attr.SetColorMatrix($matrix)
        try{
            $i=0
            foreach($name in 'atardecer','noche','ventisca'){
                $img=[Drawing.Bitmap]::new((Join-Path $dir "$name.png"))
                try{
                    $x=$i*480
                    $draw.DrawString($name.ToUpperInvariant(),$font,[Drawing.Brushes]::White,($x+12),6)
                    $draw.DrawImage($img,$x,32,480,270)
                    $r=[Drawing.Rectangle]::new($x,305,480,270)
                    $draw.DrawImage($img,$r,0,0,$img.Width,$img.Height,[Drawing.GraphicsUnit]::Pixel,$attr)
                }finally{$img.Dispose()}
                $i++
            }
        }finally{$attr.Dispose()}
        $sheet.Save((Join-Path $dir 'Guion-de-color-Nieves.png'),[Drawing.Imaging.ImageFormat]::Png)
    }finally{$draw.Dispose();$font.Dispose();$sheet.Dispose()}
    function MeanLuma([Drawing.Bitmap]$image,[int]$left,[int]$top,[int]$w,[int]$h) {
        $sum=0.0
        for($y=$top;$y -lt $top+$h;$y++){
            for($x=$left;$x -lt $left+$w;$x++){
                $p=$image.GetPixel($x,$y)
                $sum+=0.2126*$p.R+0.7152*$p.G+0.0722*$p.B
            }
        }
        $sum/($w*$h)
    }
    $contrast=[ordered]@{}
    foreach($name in 'atardecer','noche','ventisca','neutro'){
        $image=[Drawing.Bitmap]::new((Join-Path $dir "$name.png"))
        try{
            $porch=MeanLuma $image 729 388 32 12
            $beacon=MeanLuma $image 1290 538 40 11
            $pool=MeanLuma $image 1023 585 43 17
            if($name -ne 'neutro' -and ($porch-$beacon -lt 16 -or $porch-$pool -lt 3)){
                throw "El foco en gris no queda en el porche: $name"
            }
            $contrast[$name]=@{porch=$porch;beacon=$beacon;pool=$pool}
        }finally{$image.Dispose()}
    }
    $studio=[Drawing.Bitmap]::new((Join-Path $dir 'interior.png'))
    $plain=[Drawing.Bitmap]::new((Join-Path $dir 'interior-base.png'))
    try{
        $coolAir=0;$boardSheen=0
        for($y=280;$y -lt 450;$y+=3){
            for($x=775;$x -lt 900;$x+=3){
                $p=$plain.GetPixel($x,$y);$q=$studio.GetPixel($x,$y)
                if([int]$q.B-[int]$p.B -gt 14 -and ([int]$q.B-[int]$q.R) -gt 15){$coolAir++}
            }
        }
        for($y=830;$y -lt 895;$y+=3){
            for($x=690;$x -lt 1030;$x+=3){
                $p=$plain.GetPixel($x,$y);$q=$studio.GetPixel($x,$y)
                if([int]$q.B-[int]$p.B -gt 14 -and ([int]$q.B-[int]$q.R) -gt 12){$boardSheen++}
            }
        }
        if($coolAir -lt 70 -or $boardSheen -lt 50){throw "Luz de radio insuficiente: aire $coolAir madera $boardSheen"}
    }finally{$studio.Dispose();$plain.Dispose()}
    $mask=[Drawing.Bitmap]::new((Join-Path $dir 'materiales.png'))
    try{
        $powder=0;$crust=0;$damp=0
        for($y=420;$y -lt $mask.Height;$y+=3){
            for($x=0;$x -lt $mask.Width;$x+=3){
                $p=$mask.GetPixel($x,$y)
                if($p.B -gt 135 -and ([int]$p.B-[int]$p.G) -gt 26){$powder++}
                if($p.G -gt 122 -and ([int]$p.G-[int]$p.B) -gt 8 -and ([int]$p.G-[int]$p.R) -gt 12){$crust++}
                if($p.R -gt 142 -and ([int]$p.R-[int]$p.G) -gt 22 -and $p.B -lt 144){$damp++}
            }
        }
        if($powder -lt 500 -or $crust -lt 60 -or $damp -lt 60){throw "Cobertura insuficiente: polvo $powder costra $crust húmeda $damp"}
    }finally{$mask.Dispose()}
    [ordered]@{states=$reports;grayscale_contrast=$contrast;radio=@{air=$coolAir;wood=$boardSheen};coverage_samples=@{powder=$powder;crust=$crust;wet=$damp};path=$dir}|
        ConvertTo-Json -Depth 8|Tee-Object -FilePath (Join-Path $dir 'resumen.json')
}finally{
    Pop-Location
    foreach($key in $keys){[Environment]::SetEnvironmentVariable($key,$prior[$key],'Process')}
}
