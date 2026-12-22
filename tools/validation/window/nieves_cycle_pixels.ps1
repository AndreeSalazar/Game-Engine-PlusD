[CmdletBinding()]
param([Parameter(Mandatory)][string]$EvidenceDir)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$out=(Resolve-Path -LiteralPath $EvidenceDir).Path
$log=Get-Content -LiteralPath (Join-Path $out 'native-cycle.log') -Raw
if($log -match 'Vulkan validation|VUID-|Validation Error' -or
   $log -notmatch 'Nieves cycle close' -or
   $log -notmatch '(?s)Nieves cycle size 0x0.*Nieves cycle presented [1-9]' -or
   $log -notmatch '(?s)Nieves cycle injected rebuild (\d+x\d+).*Nieves cycle presented \1'){
    throw 'Evidence does not contain a complete validated Nieves cycle.'
}
$frames=@(Get-ChildItem -LiteralPath (Join-Path $out 'frames') -File -Filter '*.png')
$presented=[regex]::Matches($log,'Nieves cycle presented (\d+x\d+) spot=active')
if($presented.Count -lt 5 -or $frames.Count -ne $presented.Count -or $log -notmatch 'Nieves ash local shadow: light \d+ \| 1024x1024') {throw 'Missing local shadow/frame evidence.'}
Add-Type -AssemblyName System.Drawing
foreach($frame in $frames){
    $im=[Drawing.Bitmap]::new($frame.FullName)
    try{if($frame.BaseName -notmatch "-$($im.Width)x$($im.Height)$"){throw 'Framebuffer extent mismatch.'}}finally{$im.Dispose()}
}
# Compare only the stationary door handle shadow and a nearby control
# after rebuild/restore, not snow particles or different dimensions.
$groups=@($frames | Group-Object -Property {($_.BaseName -split '-')[-1]} |
    Where-Object {$_.Count -ge 2})
if($groups.Count -lt 2){throw 'Missing paired same-size captures.'}
$pairs=@()
foreach($group in $groups){
    $sorted=@($group.Group|Sort-Object Name)
    $first=[Drawing.Bitmap]::new($sorted[0].FullName)
    $last=[Drawing.Bitmap]::new($sorted[-1].FullName)
    try{
        $regions=@()
        foreach($roi in @(@(760,550,32,28),@(650,485,55,40))){
            $sx=$first.Width/1600.;$sy=$first.Height/900.
            $n=0;$sum=0;$diff=0
            for($y=[int]($roi[1]*$sy);$y -lt [int](($roi[1]+$roi[3])*$sy);$y++){
                for($x=[int]($roi[0]*$sx);$x -lt [int](($roi[0]+$roi[2])*$sx);$x++){
                    $a=$first.GetPixel($x,$y);$b=$last.GetPixel($x,$y)
                    $delta=[Math]::Abs([int]$a.R-[int]$b.R)+[Math]::Abs([int]$a.G-[int]$b.G)+[Math]::Abs([int]$a.B-[int]$b.B)
                    $n++;$sum+=$delta
                    if($delta -ne 0){$diff++}
                }
            }
            $mean=$sum/(3.*$n)
            if($n -lt 100 -or $mean -gt .25 -or $diff/$n -gt .05){throw "Fixed porch changed after rebuild/restore: $($group.Name) $mean"}
            $regions+=@{samples=$n;changed=$diff;mean_rgb_abs=$mean}
        }
        $pairs+=@{size=$group.Name;first=$sorted[0].Name;last=$sorted[-1].Name;shadow=$regions[0];control=$regions[1]}
    }finally{$first.Dispose();$last.Dispose()}
}
$pairs|ConvertTo-Json -Depth 4|Set-Content -LiteralPath (Join-Path $out 'pixel-regression.json') -Encoding utf8
"Nieves local shadow: active on $($frames.Count) captured frames. Paired porch regions verified. Evidence: $out"
