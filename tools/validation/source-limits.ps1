# The caller supplies a root-relative path obtained from the enumerated file.
# Only the encounter coordinator gets ten extra lines for cross-system wiring.
function Get-PlusDSourceLimit([string]$RelativePath) {
    if ($RelativePath.Replace('\', '/') -ceq 'src/vulkan/coast/outbreak.rs') { return 1010 }
    return 1000
}
