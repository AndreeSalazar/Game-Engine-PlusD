# HOST receipt. Uses the same ash loader as play, without a surface or a save file.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Project,
    [ValidateRange(1,10)][int]$Repeat=3,
    [ValidateRange(1,4294967296)][long]$MaxLayerBytes,
    [string]$Graph
)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$root=(Resolve-Path -LiteralPath "$PSScriptRoot/../..").Path
$directory=(Resolve-Path -LiteralPath $Project).Path
$stamp=Get-Date -Format 'yyyyMMdd-HHmmss-fff'
$output=Join-Path $root "No incluye/HOST/$stamp"
[void][IO.Directory]::CreateDirectory($output)
$exe=Join-Path $root 'target/debug/plusd-vulkan.exe'
$manifest=Join-Path $directory 'ProjectSettings/Project.json'
$gate=$PSBoundParameters.ContainsKey('MaxLayerBytes')
if($Graph){$Graph=(Resolve-Path -LiteralPath $Graph).Path}
$origins=@('src/vulkan/coast/inspection.rs','src/vulkan/coast/outbreak/front.rs','src/vulkan/coast/voxels.rs')
$inputs=$origins+@('src/vulkan/coast/mod.rs',
    'src/vulkan/coast/outbreak.rs','src/vulkan/project.rs','src/vulkan/session.rs','src/bin/plusd-vulkan.rs',
    'tools/plusd.ps1','tools/profiling/plusd-host.ps1','Cargo.lock','Cargo.toml')
function Get-HostEvidenceHashes {
    $table=[ordered]@{}
    foreach($relative in $inputs){$table[$relative]=(Get-FileHash -LiteralPath $relative).Hash}
    $table['ProjectSettings/Project.json']=(Get-FileHash -LiteralPath $manifest).Hash
    return $table
}
Push-Location -LiteralPath $root
try{
    $receipt=[ordered]@{schema='plusd.receipt.v1';utc=[DateTime]::UtcNow.ToString('o');status='pending'
        revision=(git rev-parse HEAD);dirty=@(git status --porcelain);rust=(rustc --version)
        os=[Environment]::OSVersion.VersionString;cpu=$env:PROCESSOR_IDENTIFIER;gpu_measured=$false
        command='tools/plusd.ps1 -Offline -Backend ash -InspectProject -Project <project>'
        repeats=$Repeat;layer_budget_bytes=$(if($gate){$MaxLayerBytes});inputs=Get-HostEvidenceHashes
        graph='not-requested';samples=@()}
    try {
        if($Graph){
            $query=@{rutas=$origins;limite=50}|ConvertTo-Json -Compress
            foreach($op in 'impacto','pruebas_afectadas'){
                $result=& $Graph --consulta $op . $query 2> "$output/$op.stderr.log"
                if($LASTEXITCODE -ne 0){throw "SUPER GRAFO falló en $op"}
                $parsed=$result -join [Environment]::NewLine|ConvertFrom-Json
                if($null -eq $parsed.total){throw "Respuesta incompleta de $op"}
                $result|Set-Content -LiteralPath "$output/$op.json" -Encoding utf8
            }
            $receipt.graph='lexical'
        }
        & pwsh -NoProfile -File tools/plusd.ps1 -Offline -Backend ash -InspectProject -Project $directory *> "$output/control.log"
        if($LASTEXITCODE -ne 0){throw "Falló la inspección. Ver $output/control.log"}
        $receipt.binary=(Get-FileHash -LiteralPath $exe).Hash
        for($i=0;$i -lt $Repeat;$i++){
            if(!$i){$json=Get-Content -LiteralPath "$output/control.log" -Tail 1}
            else{
                $json=& $exe --inspect-project $directory 2> "$output/run-$i.log"
                if($LASTEXITCODE -ne 0){throw "Inspección fallida en la repetición $i"}
            }
            $data=$json|ConvertFrom-Json
            if($data.schema -ne 'plusd.host.v1' -or $data.gpu_measured){throw 'Informe HOST no reconocido'}
            $scene=Join-Path $directory $data.sector
            $hashes=[ordered]@{sector=(Get-FileHash -LiteralPath $scene).Hash}
            foreach($layer in $data.scene.layers){
                $path=Join-Path (Split-Path -Parent $scene) $layer.file
                $hashes["layer/$($layer.file)"]=(Get-FileHash -LiteralPath $path).Hash
            }
            if(!$i){$receipt.content=$hashes}
            elseif(($hashes|ConvertTo-Json -Compress) -ne ($receipt.content|ConvertTo-Json -Compress)){throw 'El sector o sus capas cambiaron entre mediciones'}
            $receipt.samples+=@($data)
            if($gate -and $data.scene.layer_geometry_bytes -gt $MaxLayerBytes){throw "Geometría de capas fuera del presupuesto de $MaxLayerBytes bytes"}
        }
        if((Get-FileHash -LiteralPath $exe).Hash -ne $receipt.binary -or
            ((Get-HostEvidenceHashes|ConvertTo-Json -Compress) -ne ($receipt.inputs|ConvertTo-Json -Compress))){
            throw 'Cambió el ejecutable, el manifiesto o una fuente observada'
        }
        $receipt.status='passed'
    }catch{
        $receipt.status='rejected'
        $receipt.reason=$_.Exception.Message
        throw
    }finally{
        $path=Join-Path $output 'report.json'
        $receipt|ConvertTo-Json -Depth 16|Set-Content -LiteralPath $path -Encoding utf8
        Write-Output $path
    }
}finally{Pop-Location}
