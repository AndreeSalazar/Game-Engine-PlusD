param(
    [Parameter(Mandatory=$true)][string]$Log,
    [ValidateRange(30,240)][int]$Hz=75,
    [string]$SuperGrafoExe
)
$ErrorActionPreference='Stop'
$root=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).Path
$logPath=(Resolve-Path -LiteralPath $Log).Path
$inputHash=(Get-FileHash -LiteralPath $logPath -Algorithm SHA256).Hash
Write-Output "Log SHA256: $inputHash"
Push-Location $root
try {
    cargo run --locked --offline --release -q -p plusd-gpu-audit -- $logPath $Hz
    if($LASTEXITCODE -ne 0){throw 'GPU audit failed'}
    if($SuperGrafoExe){
        $sg=(Resolve-Path -LiteralPath $SuperGrafoExe).Path
        $request=cargo run --locked --offline --release -q -p plusd-gpu-audit -- $logPath $Hz --graph-request
        if($LASTEXITCODE -ne 0){throw 'GPU audit graph request failed'}
        $request=($request -join "`n")
        Write-Output 'SUPER GRAFO: lexical reverse impact (not measured cost)'
        & $sg --consulta impacto $root $request
        if($LASTEXITCODE -ne 0){throw 'SUPER GRAFO lookup failed'}
        $selected=$request | ConvertFrom-Json
        $shaderRoot=Join-Path $root 'GPU/VULKAN/plusd-vulkan/shaders'
        foreach($path in $selected.rutas){
            $prefix='GPU/VULKAN/plusd-vulkan/shaders/'
            if($path.StartsWith($prefix,[StringComparison]::Ordinal)){
                $query=@{ruta=$path.Substring($prefix.Length);limite=12}|ConvertTo-Json -Compress
                Write-Output "SUPER GRAFO: shader lexical inventory $path (not measured instructions)"
                & $sg --consulta shader $shaderRoot $query
                if($LASTEXITCODE -ne 0){throw 'SUPER GRAFO shader lookup failed'}
            }
        }
    }
    if((Get-FileHash -LiteralPath $logPath -Algorithm SHA256).Hash -ne $inputHash){throw "Log changed during audit; reject result"}
}finally{Pop-Location}
