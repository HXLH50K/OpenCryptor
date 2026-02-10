# OpenCryptor CLI 安装脚本
# 用法: .\install.ps1 [-InstallPath <路径>]

param(
    [string]$InstallPath = "$env:LOCALAPPDATA\OpenCryptor"
)

$ErrorActionPreference = "Stop"

Write-Host "====================================" -ForegroundColor Cyan
Write-Host "   OpenCryptor CLI 安装程序" -ForegroundColor Cyan
Write-Host "====================================" -ForegroundColor Cyan
Write-Host ""

# 检查是否有管理员权限（用于全局安装）
$isAdmin = ([Security.Principal.WindowsPrincipal] [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)

if ($isAdmin) {
    $defaultPath = "$env:ProgramFiles\OpenCryptor"
    if (-not $InstallPath -or $InstallPath -eq "$env:LOCALAPPDATA\OpenCryptor") {
        $InstallPath = $defaultPath
    }
    Write-Host "✓ 管理员模式: 将安装到 $InstallPath" -ForegroundColor Green
} else {
    Write-Host "→ 用户模式: 将安装到 $InstallPath" -ForegroundColor Yellow
    Write-Host "  (以管理员身份运行可安装到 Program Files)" -ForegroundColor Gray
}

Write-Host ""

# 创建安装目录
if (-not (Test-Path $InstallPath)) {
    Write-Host "创建安装目录..." -ForegroundColor Gray
    New-Item -ItemType Directory -Path $InstallPath -Force | Out-Null
}

# 获取脚本所在目录
$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path

# 复制文件
$exePath = Join-Path $ScriptDir "open-cryptor.exe"
if (-not (Test-Path $exePath)) {
    # 尝试从 target 目录找
    $exePath = Join-Path $ScriptDir "..\target\x86_64-pc-windows-msvc\release\open-cryptor.exe"
}

if (-not (Test-Path $exePath)) {
    Write-Host "❌ 错误: 找不到 open-cryptor.exe" -ForegroundColor Red
    Write-Host "请确保在正确的目录下运行此脚本" -ForegroundColor Red
    exit 1
}

Write-Host "复制可执行文件..." -ForegroundColor Gray
Copy-Item $exePath -Destination $InstallPath -Force

# 添加到 PATH
$pathScope = if ($isAdmin) { "Machine" } else { "User" }
$currentPath = [Environment]::GetEnvironmentVariable("Path", $pathScope)

if ($currentPath -notlike "*$InstallPath*") {
    Write-Host "添加到系统 PATH..." -ForegroundColor Gray
    $newPath = "$currentPath;$InstallPath"
    [Environment]::SetEnvironmentVariable("Path", $newPath, $pathScope)
    $env:Path = "$env:Path;$InstallPath"
    Write-Host "✓ 已添加到 PATH" -ForegroundColor Green
} else {
    Write-Host "✓ 已在 PATH 中" -ForegroundColor Green
}

Write-Host ""
Write-Host "====================================" -ForegroundColor Green
Write-Host "   ✓ 安装完成!" -ForegroundColor Green
Write-Host "====================================" -ForegroundColor Green
Write-Host ""
Write-Host "安装路径: $InstallPath" -ForegroundColor Cyan
Write-Host ""
Write-Host "用法示例:" -ForegroundColor Yellow
Write-Host "  open-cryptor --help" -ForegroundColor White
Write-Host "  open-cryptor decrypt -i file.crypto" -ForegroundColor White
Write-Host "  open-cryptor encrypt -i file.txt -o file.ocrypto" -ForegroundColor White
Write-Host ""
Write-Host "注意: 请重新打开终端以使 PATH 生效" -ForegroundColor Gray
