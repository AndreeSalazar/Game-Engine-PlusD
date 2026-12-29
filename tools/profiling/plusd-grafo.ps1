# Optional architecture audit. No build, network or game content required.
[CmdletBinding()]
param(
    [string]$GrafoRoot,
    [string[]]$Paths=@(
        'GPU/VULKAN/plusd-vulkan/src/present.rs',
        'GPU/VULKAN/plusd-vulkan/src/present/graph.rs',
        'GPU/VULKAN/plusd-vulkan/src/present/passes.rs',
        'GPU/VULKAN/plusd-vulkan/src/present/timer.rs',
        'GPU/VULKAN/plusd-vulkan/src/present/record.rs',
        'GPU/VULKAN/plusd-vulkan/src/present/transfer.rs',
        'GPU/VULKAN/plusd-vulkan/src/present/upload.rs',
        'GPU/VULKAN/plusd-vulkan/src/present/upload/layers.rs',
        'GPU/VULKAN/plusd-vulkan/src/present/upload/environment.rs',
        'GPU/VULKAN/plusd-vulkan/src/present/upload/fracture.rs',
        'GPU/VULKAN/plusd-vulkan/shaders/scene/compose.frag',
        'tools/profiling/plusd-frame-pacing.ps1'
    )
)
$ErrorActionPreference='Stop'
$root=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../..'))
if(!$GrafoRoot){$GrafoRoot=Join-Path $root '../SUPER GRAFO'}
$cli=@('ultra-carpetas/target/release/ultra-carpetas.exe','SUPER-GRAFO.exe','ultra-carpetas/target/release/ultra-carpetas') |
    ForEach-Object {Join-Path $GrafoRoot $_} |
    Where-Object {Test-Path -LiteralPath $_ -PathType Leaf} | Select-Object -First 1
if(!$cli){throw 'Se necesita el ejecutable local de SUPER GRAFO. Indica su carpeta con -GrafoRoot.'}
$report=Join-Path $root ('No incluye/Grafo/'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
[void][IO.Directory]::CreateDirectory($report)
Write-Output $report
$inventory=foreach($path in $Paths){
    $file=[IO.Path]::GetFullPath($path,$root)
    $relative=[IO.Path]::GetRelativePath($root,$file).Replace('\','/')
    if([IO.Path]::IsPathRooted($relative) -or $relative.StartsWith('../') -or $relative.StartsWith('No incluye/')){
        throw "Elige una fuente del motor dentro del repositorio. Ruta rechazada $relative"
    }
    $hash=(Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash
    [pscustomobject]@{path=$relative;sha256=$hash;lines=([IO.File]::ReadLines($file)|Measure-Object).Count}
}
$revision=git -C $root rev-parse HEAD
if($LASTEXITCODE){throw 'No se pudo determinar la revisión del motor.'}
[pscustomobject]@{head=$revision;tool=(Get-FileHash $cli).Hash;files=@($inventory)} |
    ConvertTo-Json -Depth 4|Set-Content -LiteralPath "$report/inputs.json" -Encoding utf8
foreach($query in 'resumen','arquitectura','impacto','pruebas_afectadas'){
    $options=if($query -in 'impacto','pruebas_afectadas'){
        @{rutas=@($inventory.path);limite=100}|ConvertTo-Json -Compress
    }else{'{}'}
    if($PSVersionTable.PSVersion -lt [version]'7.3'){$options=$options.Replace('"','\"')}
    $result=& $cli --consulta $query $root $options 2> "$report/$query.err"
    $rc=$LASTEXITCODE
    $result|Set-Content -LiteralPath "$report/$query.json" -Encoding utf8
    if($rc -ne 0 -or !$result){throw "Error de SUPER GRAFO. Revisar $report/$query.err"}
    $data=$result -join [Environment]::NewLine | ConvertFrom-Json
    if($data.recortado -or $data.indice_recortado -or $data.analisis_recortado -or $data.quedan -gt 0){
        Write-Warning "Consulta parcial en $query. Revisar límites antes de decidir."
    }
    if((Get-Item "$report/$query.err").Length){Write-Warning "Revisar $report/$query.err"}
    if($query -eq 'resumen'){Write-Output "$($data.archivos_indexados) archivos indexados, $($data.dependencias) enlaces, $($data.ciclos.total) ciclos detectados."}
    if($query -in 'impacto','pruebas_afectadas'){
        Write-Output "$query · $($data.directos) directos y $($data.indirectos) indirectos."
        foreach($path in $data.sin_enlaces_conocidos){Write-Warning "Sin enlaces conocidos para $path en $query"}
    }
}
foreach($item in $inventory){
    if((Get-FileHash -LiteralPath (Join-Path $root $item.path)).Hash -ne $item.sha256){
        throw "Cambió $($item.path) durante el análisis. Repetir la consulta."
    }
}
Write-Output 'Contrastar con build.rs, includes de shaders, pruebas internas y controles del lanzador.'
