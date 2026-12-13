<#
.SYNOPSIS
    Registers the MyPass Native Messaging Host (mypass-host.exe) for Chrome and Edge on Windows.
.EXAMPLE
    .\install-host.ps1 -ExtensionId "abcdefghijklmnopabcdefghijklmnop"
#>
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^[a-p]{32}$')]
    [string]$ExtensionId
)

$ErrorActionPreference = "Stop"

$repoRoot = Resolve-Path (Join-Path $PSScriptRoot "..\..")
$hostExe = Join-Path $repoRoot "target\release\mypass-host.exe"

if (-not (Test-Path $hostExe)) {
    Write-Host "mypass-host.exe not found in target\release. Building now..." -ForegroundColor Yellow
    Push-Location $repoRoot
    cargo build --release -p mypass-host
    Pop-Location
}

$manifestDir = Join-Path $env:APPDATA "MyPass"
New-Item -ItemType Directory -Force -Path $manifestDir | Out-Null
$manifestPath = Join-Path $manifestDir "com.mypass.host.json"

$manifest = @{
    name            = "com.mypass.host"
    description     = "MyPass Local Encrypted Vault Native Messaging Host"
    path            = $hostExe
    type            = "stdio"
    allowed_origins = @("chrome-extension://$ExtensionId/")
} | ConvertTo-Json -Depth 4

Set-Content -Path $manifestPath -Value $manifest -Encoding UTF8

$registryTargets = @(
    "HKCU:\Software\Google\Chrome\NativeMessagingHosts\com.mypass.host",
    "HKCU:\Software\Microsoft\Edge\NativeMessagingHosts\com.mypass.host",
    "HKCU:\Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\com.mypass.host"
)

foreach ($regKey in $registryTargets) {
    New-Item -Path $regKey -Force | Out-Null
    Set-ItemProperty -Path $regKey -Name "(Default)" -Value $manifestPath
}

Write-Host ""
Write-Host "MyPass Native Messaging Host installed successfully!" -ForegroundColor Green
Write-Host "  Host binary : $hostExe"
Write-Host "  Manifest    : $manifestPath"
Write-Host "  Extension ID: $ExtensionId"
Write-Host ""
Write-Host "Reload the extension in Chrome/Edge and click any email or password field to test." -ForegroundColor Cyan
