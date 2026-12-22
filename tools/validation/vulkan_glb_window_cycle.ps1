[CmdletBinding()]
param([switch]$UseExistingBuild, [ValidateRange(0,5000)][int]$ReadyDelayMs = 0, [switch]$Nieves)
# Stable compatibility entry point for the documented window-cycle command.
$ErrorActionPreference = 'Stop'
& (Join-Path $PSScriptRoot 'window/vulkan_glb_window_cycle.ps1') @PSBoundParameters
