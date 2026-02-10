# OpenCryptor CLI 打包脚本
# 用法: .\build-release.ps1 [-SkipMsi]

param(
    [switch]$SkipMsi
)

$ErrorActionPreference = "Stop"

Write-Host "====================================" -ForegroundColor Cyan
Write-Host "   OpenCryptor CLI 打包脚本" -ForegroundColor Cyan
Write-Host "====================================" -ForegroundColor Cyan
Write-Host ""

# 获取版本号
$cargoToml = Get-Content "Cargo.toml" -Raw
if ($cargoToml -match 'version\s*=\s*"([^"]+)"') {
    $version = $matches[1]
} else {
    $version = "0.1.0"
}

Write-Host "版本: $version" -ForegroundColor Green
Write-Host ""

# WiX Toolset 路径
$wixBinPath = "C:\Program Files (x86)\WiX Toolset v3.14\bin"

# 编译 Release 版本
Write-Host "[1/5] 编译 Release 版本..." -ForegroundColor Yellow
cargo build --release
if ($LASTEXITCODE -ne 0) {
    Write-Host "❌ 编译失败" -ForegroundColor Red
    exit 1
}
Write-Host "✓ 编译完成" -ForegroundColor Green
Write-Host ""

# 复制 exe 到 target/release（cargo-wix 需要）
Write-Host "[2/5] 准备构建环境..." -ForegroundColor Yellow
New-Item -ItemType Directory -Path target\release -Force | Out-Null
Copy-Item "target\x86_64-pc-windows-msvc\release\open-cryptor.exe" -Destination "target\release\" -Force
Write-Host "✓ 准备完成" -ForegroundColor Green
Write-Host ""

# 创建发布目录
$releaseDir = "release"
$distDir = "$releaseDir\OpenCryptor-$version-windows-x64"

Write-Host "[3/5] 创建发布目录..." -ForegroundColor Yellow
if (Test-Path $distDir) {
    Remove-Item -Recurse -Force $distDir
}
New-Item -ItemType Directory -Path $distDir -Force | Out-Null
Write-Host "✓ 目录: $distDir" -ForegroundColor Green
Write-Host ""

# 复制文件
Write-Host "[4/5] 复制文件..." -ForegroundColor Yellow

# 可执行文件
Copy-Item "target\x86_64-pc-windows-msvc\release\open-cryptor.exe" -Destination $distDir
Write-Host "  ✓ open-cryptor.exe" -ForegroundColor Gray

# 安装脚本
Copy-Item "installer\install.ps1" -Destination $distDir
Copy-Item "installer\uninstall.ps1" -Destination $distDir
Write-Host "  ✓ install.ps1" -ForegroundColor Gray
Write-Host "  ✓ uninstall.ps1" -ForegroundColor Gray

# README
if (Test-Path "README.md") {
    Copy-Item "README.md" -Destination $distDir
    Write-Host "  ✓ README.md" -ForegroundColor Gray
}

# LICENSE (如果存在)
if (Test-Path "LICENSE") {
    Copy-Item "LICENSE" -Destination $distDir
    Write-Host "  ✓ LICENSE" -ForegroundColor Gray
}

Write-Host ""

# 创建 ZIP 包和 MSI
Write-Host "[5/5] 创建安装包..." -ForegroundColor Yellow

# ZIP 包
$zipPath = "$releaseDir\OpenCryptor-$version-windows-x64.zip"
if (Test-Path $zipPath) {
    Remove-Item $zipPath
}
Compress-Archive -Path $distDir -DestinationPath $zipPath
Write-Host "  ✓ ZIP: $zipPath" -ForegroundColor Gray

# MSI 包 (需要 WiX Toolset)
$msiPath = "target\wix\open-cryptor-$version-x86_64.msi"
if (-not $SkipMsi) {
    if (Test-Path $wixBinPath) {
        Write-Host "  → 生成 MSI 安装包..." -ForegroundColor Gray
        $env:ErrorActionPreference = "SilentlyContinue"
        cargo wix --nocapture -b $wixBinPath 2>&1 | Out-Null
        $env:ErrorActionPreference = "Stop"
        if (Test-Path $msiPath) {
            Copy-Item $msiPath -Destination "$releaseDir\OpenCryptor-$version-windows-x64.msi" -Force
            Write-Host "  ✓ MSI: $releaseDir\OpenCryptor-$version-windows-x64.msi" -ForegroundColor Gray
        } else {
            Write-Host "  ⚠ MSI 生成失败" -ForegroundColor Yellow
        }
    } else {
        Write-Host "  ⚠ WiX Toolset 未安装，跳过 MSI 生成" -ForegroundColor Yellow
    }
}

Write-Host ""

# 显示文件信息
$exeSize = (Get-Item "$distDir\open-cryptor.exe").Length / 1MB
$zipSize = (Get-Item $zipPath).Length / 1MB

Write-Host "====================================" -ForegroundColor Green
Write-Host "   ✓ 打包完成!" -ForegroundColor Green
Write-Host "====================================" -ForegroundColor Green
Write-Host ""
Write-Host "发布文件:" -ForegroundColor Cyan
Write-Host "  目录: $distDir" -ForegroundColor White
Write-Host "  ZIP:  $zipPath" -ForegroundColor White
if (Test-Path "$releaseDir\OpenCryptor-$version-windows-x64.msi") {
    $msiSize = (Get-Item "$releaseDir\OpenCryptor-$version-windows-x64.msi").Length / 1MB
    Write-Host "  MSI:  $releaseDir\OpenCryptor-$version-windows-x64.msi" -ForegroundColor White
}
Write-Host ""
Write-Host "文件大小:" -ForegroundColor Cyan
Write-Host "  EXE: $([math]::Round($exeSize, 2)) MB" -ForegroundColor White
Write-Host "  ZIP: $([math]::Round($zipSize, 2)) MB" -ForegroundColor White
if ($msiSize) {
    Write-Host "  MSI: $([math]::Round($msiSize, 2)) MB" -ForegroundColor White
}
Write-Host ""
Write-Host "发布内容:" -ForegroundColor Cyan
Get-ChildItem $distDir | ForEach-Object {
    Write-Host "  - $($_.Name)" -ForegroundColor White
}
