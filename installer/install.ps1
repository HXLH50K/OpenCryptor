# OpenCryptor CLI install script
# Usage: .\install.ps1 [-InstallPath <path>]

param(
    [string]$InstallPath = "$env:LOCALAPPDATA\OpenCryptor"
)

$ErrorActionPreference = "Stop"

Write-Host "====================================" -ForegroundColor Cyan
Write-Host "   OpenCryptor CLI Installer" -ForegroundColor Cyan
Write-Host "====================================" -ForegroundColor Cyan
Write-Host ""

# Check for admin privileges (for global install)
$isAdmin = ([Security.Principal.WindowsPrincipal] [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)

if ($isAdmin) {
    $defaultPath = "$env:ProgramFiles\OpenCryptor"
    if (-not $InstallPath -or $InstallPath -eq "$env:LOCALAPPDATA\OpenCryptor") {
        $InstallPath = $defaultPath
    }
    Write-Host "Admin mode: installing to $InstallPath" -ForegroundColor Green
}
else {
    Write-Host "User mode: installing to $InstallPath" -ForegroundColor Yellow
    Write-Host "  (Run as admin to install to Program Files)" -ForegroundColor Gray
}

Write-Host ""

# Create install directory
if (-not (Test-Path $InstallPath)) {
    Write-Host "Creating install directory..." -ForegroundColor Gray
    New-Item -ItemType Directory -Path $InstallPath -Force | Out-Null
}

# Get script directory
$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path

# Copy files
$exePath = Join-Path $ScriptDir "open-cryptor.exe"
if (-not (Test-Path $exePath)) {
    # Try to find in target directory
    $exePath = Join-Path $ScriptDir "..\target\x86_64-pc-windows-msvc\release\open-cryptor.exe"
}

if (-not (Test-Path $exePath)) {
    Write-Host "Error: cannot find open-cryptor.exe" -ForegroundColor Red
    Write-Host "Make sure to run this script from the correct directory" -ForegroundColor Red
    exit 1
}

Write-Host "Copying executable..." -ForegroundColor Gray
Copy-Item $exePath -Destination $InstallPath -Force

# Create command aliases (ocrypt.cmd and op.cmd)
Write-Host "Creating command aliases..." -ForegroundColor Gray
$aliasContent = "@`"%~dp0open-cryptor.exe`" %*"
Set-Content -Path (Join-Path $InstallPath "ocrypt.cmd") -Value $aliasContent -Encoding ASCII
Set-Content -Path (Join-Path $InstallPath "op.cmd") -Value $aliasContent -Encoding ASCII
Write-Host "Created aliases: ocrypt, op" -ForegroundColor Green

# Add to PATH
$pathScope = if ($isAdmin) { "Machine" } else { "User" }
$currentPath = [Environment]::GetEnvironmentVariable("Path", $pathScope)

if ($currentPath -notlike "*$InstallPath*") {
    Write-Host "Adding to system PATH..." -ForegroundColor Gray
    $newPath = "$currentPath;$InstallPath"
    [Environment]::SetEnvironmentVariable("Path", $newPath, $pathScope)
    $env:Path = "$env:Path;$InstallPath"
    Write-Host "Added to PATH" -ForegroundColor Green
}
else {
    Write-Host "Already in PATH" -ForegroundColor Green
}

Write-Host ""
Write-Host "====================================" -ForegroundColor Green
Write-Host "   Installation complete!" -ForegroundColor Green
Write-Host "====================================" -ForegroundColor Green
Write-Host ""
Write-Host "Install path: $InstallPath" -ForegroundColor Cyan
Write-Host ""
Write-Host "Usage examples:" -ForegroundColor Yellow
Write-Host "  open-cryptor --help" -ForegroundColor White
Write-Host "  open-cryptor decrypt file.crypto" -ForegroundColor White
Write-Host "  ocrypt d file.crypto -p password" -ForegroundColor White
Write-Host "  op file.crypto" -ForegroundColor White
Write-Host ""
Write-Host "Note: Restart your terminal for PATH changes to take effect" -ForegroundColor Gray
