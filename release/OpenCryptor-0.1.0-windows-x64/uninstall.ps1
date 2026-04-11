# OpenCryptor CLI uninstall script
# Usage: .\uninstall.ps1

param(
  [string]$InstallPath
)

$ErrorActionPreference = "Stop"

Write-Host "====================================" -ForegroundColor Cyan
Write-Host "   OpenCryptor CLI Uninstaller" -ForegroundColor Cyan
Write-Host "====================================" -ForegroundColor Cyan
Write-Host ""

# Check for admin privileges
$isAdmin = ([Security.Principal.WindowsPrincipal] [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)

# Find install location
$possiblePaths = @(
  "$env:ProgramFiles\OpenCryptor",
  "$env:LOCALAPPDATA\OpenCryptor"
)

if ($InstallPath) {
  $possiblePaths = @($InstallPath) + $possiblePaths
}

$foundPath = $null
foreach ($path in $possiblePaths) {
  if (Test-Path (Join-Path $path "open-cryptor.exe")) {
    $foundPath = $path
    break
  }
}

if (-not $foundPath) {
  Write-Host "OpenCryptor installation not found" -ForegroundColor Red
  Write-Host "Checked paths:" -ForegroundColor Gray
  foreach ($path in $possiblePaths) {
    Write-Host "  - $path" -ForegroundColor Gray
  }
  exit 1
}

Write-Host "Found installation: $foundPath" -ForegroundColor Green
Write-Host ""

# Confirm uninstall
$confirm = Read-Host "Uninstall OpenCryptor? (y/N)"
if ($confirm -ne "y" -and $confirm -ne "Y") {
  Write-Host "Uninstall cancelled" -ForegroundColor Yellow
  exit 0
}

# Delete files (including aliases ocrypt.cmd and op.cmd)
Write-Host "Deleting files..." -ForegroundColor Gray
Remove-Item -Path $foundPath -Recurse -Force

# Remove from PATH
foreach ($scope in @("User", "Machine")) {
  try {
    $currentPath = [Environment]::GetEnvironmentVariable("Path", $scope)
    if ($currentPath -like "*$foundPath*") {
      Write-Host "Removing from $scope PATH..." -ForegroundColor Gray
      $newPath = ($currentPath -split ";" | Where-Object { $_ -ne $foundPath }) -join ";"
      [Environment]::SetEnvironmentVariable("Path", $newPath, $scope)
    }
  }
  catch {
    # May not have permission to modify Machine-level PATH
  }
}

Write-Host ""
Write-Host "====================================" -ForegroundColor Green
Write-Host "   Uninstall complete!" -ForegroundColor Green
Write-Host "====================================" -ForegroundColor Green
