param([Parameter(Mandatory=$true)][string]$Exe,[Parameter(Mandatory=$true)][string]$Output)
$ErrorActionPreference='Stop'
if(Test-Path $Output){throw 'Output directory must be new'}
$root=(Resolve-Path (Join-Path $PSScriptRoot '../../..')).Path
$fixture=Join-Path $root 'No incluye/Loading-05/Cohort/QA-Loading-Corridor'
$Exe=(Resolve-Path $Exe).Path
New-Item -ItemType Directory -Path $Output | Out-Null
$out=(Resolve-Path $Output).Path
Get-ChildItem Env:PLUSD_* | ForEach-Object {Remove-Item -LiteralPath ('Env:'+$_.Name)}
$env:PLUSD_VK_ENTRADA_FIJA='1';$env:PLUSD_VK_ENCUENTRO='1';$env:PLUSD_MAX_FPS='60';$env:PLUSD_VK_FRAMES='360';$env:PLUSD_LOADING_REPLAY='1'
$env:PLUSD_LOADING_AUDIT='1';$env:PLUSD_STREAM_ASYNC='1';$env:PLUSD_LOADING_GPU_STAGE='1';$env:PLUSD_LOADING_GPU_BURST='1'
$env:PLUSD_CPU_PACK='reuse-nasm';$env:PLUSD_ASH_DECODE='block-nasm';$env:PLUSD_CPU_BOUNDS='nasm'
$rows=@()
function Run-Scene($label,$mode,$lv,$audit,$capture){
    $env:PLUSD_CPU_FRUSTUM=$mode;$env:PLUSD_VECTOR_LANTERN=$lv
    if($audit){$env:PLUSD_CPU_FRUSTUM_AUDIT='1'}else{Remove-Item Env:PLUSD_CPU_FRUSTUM_AUDIT -ErrorAction SilentlyContinue}
    if($capture){$env:PLUSD_VK_CAPTURA_PNG=Join-Path $out "$label.png";Remove-Item Env:PLUSD_FRAME_PACING -ErrorAction SilentlyContinue}else{Remove-Item Env:PLUSD_VK_CAPTURA_PNG -ErrorAction SilentlyContinue;$env:PLUSD_FRAME_PACING='1'}
    $log=Join-Path $out "$label.log"
    & $Exe --project $fixture --resolution 1280x720 --surface-quality standard *> $log
    if($LASTEXITCODE){throw "Runtime failed: $label"}
    $t=Get-Content $log -Raw
    if($t -notmatch '360 frames presentados' -or $t -match 'C07_CPU_FRUSTUM_MISMATCH'){throw "Failed frames/equivalence: $label"}
    $positions=@([regex]::Matches($t,'C07_STREAM id=(\d+) hit=\w+ prepare_us=\d+ upload_us=\d+ pos_x=([-\d.]+) pos_z=([-\d.]+)')|ForEach-Object {"$($_.Groups[1].Value):$($_.Groups[2].Value):$($_.Groups[3].Value)"})
    if($positions.Count -ne 24){throw "Expected 24 positions: $label got $($positions.Count)"}
    $audited=0
    if($audit){
        $actual=if($mode -eq 'nasm'){'Nasm'}else{'Rust'}
        $matches=[regex]::Matches($t,"C07_CPU_FRUSTUM backend=$actual tested=\d+ audited=(\d+)")
        $audited=($matches|ForEach-Object{[long]$_.Groups[1].Value}|Measure-Object -Sum).Sum
        if($audited -le 0){throw "Native/Prepared mode not exercised: $label"}
    }
    $pace=[regex]::Match($t,'PlusD pacing: ([^\r\n]+)').Groups[1].Value
    $r=[pscustomobject]@{label=$label;mode=$mode;lv=$lv;audit=$audit;audited=$audited;pacing=$pace;positions=$positions}
    Write-Host "$label mode=$mode lv=$lv audited=$audited $pace"
    return $r
}
foreach($case in @(
    @('AUDIT-FLAT','nasm','0',$true,$false),
    @('AUDIT-LV','nasm','2',$true,$false),
    @('AUDIT-RUST','rust','2',$true,$false),
    @('A1','legacy','2',$false,$false),
    @('B1','nasm','2',$false,$false),
    @('B2','nasm','2',$false,$false),
    @('A2','legacy','2',$false,$false),
    @('C-A','legacy','2',$false,$true),
    @('C-B','nasm','2',$false,$true),
    @('C-A2','legacy','2',$false,$true)
)){
    $rows+=Run-Scene $case[0] $case[1] $case[2] $case[3] $case[4]
    $rows|ConvertTo-Json -Depth 5|Set-Content -Encoding utf8NoBOM (Join-Path $out 'runs.json')
}
foreach($r in $rows){if(($r.positions -join ';') -ne ($rows[0].positions -join ';')){throw "Position mismatch: $($r.label)"}}
Add-Type -AssemblyName System.Drawing
function Pixel-Diff($a,$b) {
    $x=[System.Drawing.Bitmap]::new($a);$y=[System.Drawing.Bitmap]::new($b)
    try{
        if($x.Width-ne$y.Width-or$x.Height-ne$y.Height){throw 'Image dimensions differ'}
        $max=0
        for($j=0;$j-lt$x.Height;$j++){for($i=0;$i-lt$x.Width;$i++){
            $p=$x.GetPixel($i,$j);$q=$y.GetPixel($i,$j)
            $max=[Math]::Max($max,[Math]::Max([Math]::Abs([int]$p.R-$q.R),[Math]::Max([Math]::Abs([int]$p.G-$q.G),[Math]::Abs([int]$p.B-$q.B))))
        }}
        return $max
    }finally{$x.Dispose();$y.Dispose()}
}
$ab=Pixel-Diff (Join-Path $out 'C-A.png') (Join-Path $out 'C-B.png')
$aa=Pixel-Diff (Join-Path $out 'C-A.png') (Join-Path $out 'C-A2.png')
@{AB_max_RGB8=$ab;AA_max_RGB8=$aa;rows=$rows.Count}|ConvertTo-Json|Set-Content -Encoding utf8NoBOM (Join-Path $out 'summary.json')
Write-Host "RGB8 AB=$ab AA=$aa"
if($ab-gt 1 -or $aa-gt 1){throw 'Image gate failed'}
