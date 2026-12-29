$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'source-limits.ps1')
foreach ($path in 'src/vulkan/coast/outbreak.rs','src\vulkan\coast\outbreak.rs') {
    $limit = Get-PlusDSourceLimit $path
    if (1010 -gt $limit -or 1011 -le $limit) { throw "Incorrect exception for $path" }
}
foreach ($path in 'outbreak.rs','src/vulkan/coast/outbreak/tests.rs','src/vulkan/other/outbreak.rs',
    'src/vulkan/coast/outbreak.rs.bak','GPU/VULKAN/plusd-vulkan/src/present.rs') {
    if ((Get-PlusDSourceLimit $path) -ne 1000) { throw "Unexpected exception for $path" }
}
Write-Output 'OK: one exact path, both separators, 1010 accepted, 1011 rejected.'
