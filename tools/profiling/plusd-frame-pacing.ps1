# Run after tools/plusd.ps1 -Run -Release -Backend ash -Project <path>.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Project,
    [ValidateSet('raster','software')][string[]]$Modes=@('raster','software'),
    [ValidatePattern('^[0-9]{3,4}x[0-9]{3,4}$')][string[]]$Resolutions=@('1280x720'),
    [ValidateRange(1,1664)][int]$Blocks=30,
    [switch]$Encounter
)
$ErrorActionPreference='Stop'
$root=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
$dir=(Resolve-Path -LiteralPath $Project).Path
$exe=Join-Path $root 'target/release/plusd-vulkan.exe'
$manifest=Join-Path $dir 'ProjectSettings/Project.json'
$scene=Join-Path $dir (Get-Content -Raw -LiteralPath $manifest|ConvertFrom-Json).start_scene
$paths=@($exe,$manifest,$scene)
function Get-PacingInputs {
    @(foreach($f in $paths){(Get-FileHash -LiteralPath $f).Hash}) -join '/'
}
$hash=Get-PacingInputs
$frames=121+60*$Blocks
$output=Join-Path $root ("No incluye/FramePacing/"+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
[void][IO.Directory]::CreateDirectory($output)
Write-Output $output
$rows=@()
foreach($size in $Resolutions){
    foreach($mode in $Modes){
        $psi=[Diagnostics.ProcessStartInfo]::new()
        $psi.FileName=$exe
        $psi.WorkingDirectory=$root
        $psi.UseShellExecute=$false
        $psi.RedirectStandardError=$true
        $psi.RedirectStandardOutput=$true
        $psi.StandardErrorEncoding=[Text.Encoding]::UTF8
        $psi.StandardOutputEncoding=[Text.Encoding]::UTF8
        foreach($arg in @('--project',$dir,'--resolution',$size,'--max-fps','0')){
            $psi.ArgumentList.Add($arg)
        }
        foreach($key in @($psi.Environment.Keys)){
            if($key -like 'PLUSD_*'){[void]$psi.Environment.Remove($key)}
        }
        $psi.Environment['PLUSD_VK_ENTRADA_FIJA']='1'
        $psi.Environment['PLUSD_LIGHTING']=$mode
        $psi.Environment['PLUSD_FRAME_PACING']='1'
        $psi.Environment['PLUSD_GPU_TIMINGS']='1'
        $psi.Environment['PLUSD_VK_FRAMES']=[string]$frames
        if($Encounter){$psi.Environment['PLUSD_VK_ENCUENTRO']='1'}
        $process=[Diagnostics.Process]::Start($psi)
        try {
            $err=$process.StandardError.ReadToEndAsync()
            $out=$process.StandardOutput.ReadToEndAsync()
            $process.WaitForExit()
            $raw=$err.GetAwaiter().GetResult()+$out.GetAwaiter().GetResult()
            $log=Join-Path $output "$($rows.Count)-$size-$mode.log"
            $raw|Set-Content -LiteralPath $log -Encoding utf8
            $pacing=[regex]::Match($raw,'PlusD pacing: warmup=120 samples=(\d+) fps=([\d.]+) p50_ms=([\d.]+) p95_ms=([\d.]+) p99_ms=([\d.]+) max_ms=([\d.]+) over_60hz=(\d+) prepare_p95_ms=([\d.]+) fence_p95_ms=([\d.]+) remainder_p95_ms=([\d.]+)')
            $gpu=[regex]::Matches($raw,'sombras ([\d.]+) ms · escena ([\d.]+) ms · composición e historial ([\d.]+) ms')
            $drawWait=[regex]::Match($raw,'draw_fence_p95_ms=([\d.]+)')
            $active=if($mode -eq 'software'){'software BVH'}else{'luz de mundo · raster'}
            if($process.ExitCode -ne 0 -or !$pacing.Success -or !$drawWait.Success -or [int]$pacing.Groups[1].Value -ne $Blocks*60 -or
               !$raw.Contains($active) -or !$raw.Contains("$frames frames presentados") -or
               !$raw.Contains("ventana $size · swapchain $size") -or $raw -match "ventana (?!$size · swapchain $size)" -or
               !$raw.Contains('max_fps=0') -or $gpu.Count -ne ($Blocks+2) -or (Get-PacingInputs) -ne $hash){
                throw "Muestra inválida. Revisar $log"
            }
            $avg=foreach($k in 1..3){
                $values=foreach($i in 2..($gpu.Count-1)){[double]$gpu[$i].Groups[$k].Value}
                [Math]::Round(($values|Measure-Object -Average).Average,3)
            }
            $m=$pacing.Groups
            $rows+=[pscustomobject]@{
                size=$size;mode=$mode;fps=[double]$m[2].Value;p50=[double]$m[3].Value
                p95=[double]$m[4].Value;p99=[double]$m[5].Value;max=[double]$m[6].Value
                overBudget=[int]$m[7].Value;prepareP95=[double]$m[8].Value
                fenceP95=[double]$m[9].Value;remainderP95=[double]$m[10].Value
                drawFenceP95=[double]$drawWait.Groups[1].Value
                shadowMs=$avg[0];sceneMs=$avg[1];composeMs=$avg[2]
            }
            [pscustomobject]@{inputs=$hash;warmup=120;intervals=$Blocks*60;encounter=[bool]$Encounter;runs=$rows}|
                ConvertTo-Json -Depth 4|Set-Content -LiteralPath "$output/report.json" -Encoding utf8
            $rows[-1]|Format-Table size,mode,fps,p95,p99,max,overBudget,shadowMs,sceneMs,composeMs
        } finally {
            $process.Dispose()
        }
    }
}
