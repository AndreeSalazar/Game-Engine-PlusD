param([Parameter(Mandatory=$true)][string]$Exe,[Parameter(Mandatory=$true)][string]$WallProject,[Parameter(Mandatory=$true)][string]$RainProject,[Parameter(Mandatory=$true)][string]$Output)
$ErrorActionPreference='Stop'
if(Test-Path $Output){throw 'new output directory required'}
$Exe=(Resolve-Path $Exe).Path;$WallProject=(Resolve-Path $WallProject).Path;$RainProject=(Resolve-Path $RainProject).Path
New-Item -ItemType Directory $Output|Out-Null;$out=(Resolve-Path $Output).Path
Get-ChildItem Env:PLUSD_*|ForEach-Object{Remove-Item -LiteralPath ('Env:'+$_.Name)}
$env:PLUSD_VK_ENTRADA_FIJA='1';$env:PLUSD_VK_ENCUENTRO='1'
$rows=@()
function Invoke-Scene($project,$label,$pilot,$stage,$capture){
 $env:PLUSD_WET_ATLAS_REFLECTIONS=$pilot
 if($stage){$env:PLUSD_SHADOW_STAGE=$stage}else{Remove-Item Env:PLUSD_SHADOW_STAGE -ErrorAction SilentlyContinue}
 if($capture){
  $env:PLUSD_VK_FRAMES='48';$env:PLUSD_VK_VALIDATION='1';$env:PLUSD_VK_SYNC_VALIDATION='1';$env:PLUSD_MAX_FPS='60'
  foreach($k in @('PLUSD_UNCAPPED_EXAM','PLUSD_FRAME_PACING')){Remove-Item -LiteralPath "Env:$k" -ErrorAction SilentlyContinue}
  $d=Join-Path $out $label;New-Item -ItemType Directory $d|Out-Null
  $env:PLUSD_VK_SECUENCIA=$d
 }else{
  foreach($k in @('PLUSD_VK_SECUENCIA','PLUSD_VK_VALIDATION','PLUSD_VK_SYNC_VALIDATION')){Remove-Item -LiteralPath "Env:$k" -ErrorAction SilentlyContinue}
  $env:PLUSD_MAX_FPS='0';$env:PLUSD_VK_FRAMES='361';$env:PLUSD_FRAME_PACING='1';$env:PLUSD_UNCAPPED_EXAM='measure'
 }
 $log=Join-Path $out "$label.log"
 & $Exe --project $project --resolution 1920x1080 --surface-quality high --world-lighting raster *> $log
 if($LASTEXITCODE){throw "failed $label"}
 $t=Get-Content $log -Raw
 $frames=if($capture){48}else{361}
 if($t -notmatch "$frames frames presentados" -or $t -match 'VUID-|Validation Error'){throw "invalid $label"}
 if($capture -and @(Get-ChildItem $d -Filter *.png).Count-ne12){throw "Expected 12 images: $label"}
 $pace=[regex]::Match($t,'PlusD pacing: ([^\r\n]+)').Groups[1].Value
 if(!$capture -and !$pace){throw "Missing pacing $label"}
 Write-Host "$label $pace"
 return [pscustomobject]@{label=$label;pilot=$pilot;stage=$stage;capture=$capture;pacing=$pace;frames=$frames}
}
foreach($bank in @(@('wall',$WallProject),@('rain',$RainProject))){
 $name=$bank[0];$project=$bank[1]
 foreach($case in @(@('A','0',''),@('B','1',''),@('A2','0',''),@('Mask','0','reflections-atlas-mask'))){
   $rows+=Invoke-Scene $project "$name-$($case[0])" $case[1] $case[2] $true
   $rows|ConvertTo-Json -Depth 4|Set-Content -Encoding utf8NoBOM (Join-Path $out 'runs.json')
 }
 foreach($case in @(@('A1','0'),@('B1','1'),@('B2','1'),@('A2','0'))){
   $rows+=Invoke-Scene $project "$name-perf-$($case[0])" $case[1] '' $false
   $rows|ConvertTo-Json -Depth 4|Set-Content -Encoding utf8NoBOM (Join-Path $out 'runs.json')
 }
}
# Sample every 8th pixel, three poses. This is a visual-diagnostic metric, not
# per-pixel ground truth: the rain clock is not deterministic between processes.
Add-Type -AssemblyName System.Drawing
$metrics=@()
foreach($bank in @('wall','rain')){
 foreach($frame in @(0,5,10)){
  $name='toma-{0:D4}.png' -f $frame
  $images=@(); foreach($case in @('A','B','A2','Mask')){$images += [System.Drawing.Bitmap]::new((Join-Path $out "$bank-$case/$name"))}
  $count=0;$ab=0.;$aa=0.;$outsideAB=0.;$outsideAA=0.;$outside=0
  try{for($y=0;$y-lt1080;$y+=8){for($x=0;$x-lt1920;$x+=8){
   $a=$images[0].GetPixel($x,$y);$b=$images[1].GetPixel($x,$y);$c=$images[2].GetPixel($x,$y);$m=$images[3].GetPixel($x,$y)
   $ab1=([Math]::Abs([int]$b.R-$a.R)+[Math]::Abs([int]$b.G-$a.G)+[Math]::Abs([int]$b.B-$a.B))/3.
   $aa1=([Math]::Abs([int]$c.R-$a.R)+[Math]::Abs([int]$c.G-$a.G)+[Math]::Abs([int]$c.B-$a.B))/3.
   if($m.R-ge16){$count++;$ab+=$ab1;$aa+=$aa1}else{$outside++;$outsideAB+=$ab1;$outsideAA+=$aa1}
  }}}finally{foreach($im in $images){$im.Dispose()}}
  $metrics+=[pscustomobject]@{bank=$bank;frame=$frame*4;mask_samples=$count;mask_ab_mae=$ab/[Math]::Max(1,$count);mask_aa_mae=$aa/[Math]::Max(1,$count);outside_ab_mae=$outsideAB/[Math]::Max(1,$outside);outside_aa_mae=$outsideAA/[Math]::Max(1,$outside)}
 }
}
$metrics|ConvertTo-Json -Depth 3|Set-Content -Encoding utf8NoBOM (Join-Path $out 'metrics.json')
$metrics|Format-Table
