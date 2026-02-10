# OpenCryptor CLI 卸载脚本
# 用法: .\uninstall.ps1

param(
  [string]$InstallPath
)

$ErrorActionPreference = "Stop"

Write-Host "====================================" -ForegroundColor Cyan
Write-Host "   OpenCryptor CLI 卸载程序" -ForegroundColor Cyan
Write-Host "====================================" -ForegroundColor Cyan
Write-Host ""

# 检查是否有管理员权限
$isAdmin = ([Security.Principal.WindowsPrincipal] [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)

# 查找安装位置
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
  Write-Host "❌ 未找到 OpenCryptor 安装" -ForegroundColor Red
  Write-Host "检查的路径:" -ForegroundColor Gray
  foreach ($path in $possiblePaths) {
    Write-Host "  - $path" -ForegroundColor Gray
  }
  exit 1
}

Write-Host "找到安装: $foundPath" -ForegroundColor Green
Write-Host ""

# 确认卸载
$confirm = Read-Host "确定要卸载 OpenCryptor 吗? (y/N)"
if ($confirm -ne "y" -and $confirm -ne "Y") {
  Write-Host "取消卸载" -ForegroundColor Yellow
  exit 0
}

# 删除文件
Write-Host "删除文件..." -ForegroundColor Gray
Remove-Item -Path $foundPath -Recurse -Force

# 从 PATH 中移除
foreach ($scope in @("User", "Machine")) {
  try {
    $currentPath = [Environment]::GetEnvironmentVariable("Path", $scope)
    if ($currentPath -like "*$foundPath*") {
      Write-Host "从 $scope PATH 中移除..." -ForegroundColor Gray
      $newPath = ($currentPath -split ";" | Where-Object { $_ -ne $foundPath }) -join ";"
      [Environment]::SetEnvironmentVariable("Path", $newPath, $scope)
    }
  }
  catch {
    # 可能没有权限修改 Machine 级别的 PATH
  }
}

Write-Host ""
Write-Host "====================================" -ForegroundColor Green
Write-Host "   ✓ 卸载完成!" -ForegroundColor Green
Write-Host "====================================" -ForegroundColor Green
