# OpenCryptor

> [English](README.md)

**兼容 MacPaw Encrypto 的跨平台 .crypto 文件加密解密工具**

[![Rust](https://img.shields.io/badge/Rust-1.70+-orange.svg)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux-green.svg)]()

---

## 为什么选择 OpenCryptor？

- **跨平台** — Encrypto 仅支持 macOS/Windows，OpenCryptor 可在任何 Rust 支持的平台运行
- **CLI + GUI** — 可脚本化的命令行工具 + 可选图形界面
- **智能模式** — 直接传入文件，自动判断显示信息或解密
- **极速** — 解密速度 800 MiB/s，3.68 GB 文件仅需 5 秒，内存占用约 4 MB
- **开源** — 完全开源，可审计加密实现

## 快速开始

```bash
# 查看文件信息（无需密码）
open-cryptor file.crypto

# 解密
open-cryptor file.crypto -p password

# 加密
open-cryptor e secret.pdf -o secret.ocrypto -p password
```

安装后可用短别名：`ocrypt`、`op`

```bash
op file.crypto -p password      # 最简形式
```

## 兼容性

| 操作 | 支持 |
|------|:----:|
| Encrypto → OpenCryptor（解密）| ✅ |
| OpenCryptor → OpenCryptor | ✅ |
| OpenCryptor → Encrypto | ❌ |

> OpenCryptor 创建的 `.ocrypto` 文件无法被 MacPaw Encrypto 打开（单向兼容设计）。
(我确实尝试过让 `.ocrypto` 文件能被 Encrypto 打开，但搞不定。所以目前就这样了。)

## 文档

| 文档 | 说明 |
|------|------|
| **[安装指南](docs/installation.zh-CN.md)** | 下载、安装、配置别名 |
| **[使用指南](docs/usage.zh-CN.md)** | 解密、加密、批量处理、全部选项 |
| **[从源码编译](docs/building.zh-CN.md)** | 编译 CLI 和 GUI、项目结构 |
| [设计文档](docs/design-doc.md) | 文件格式规范和架构 |
| [CLI 设计](docs/cli-design.md) | 详细的 CLI 接口设计 |
| [开发计划](docs/TODO.md) | 路线图和任务跟踪 |

## 功能一览

| 功能 | 状态 |
|------|:----:|
| AES-128/192/256-CBC 加解密 | ✅ |
| PBKDF2-HMAC-SHA256 密钥派生 | ✅ |
| HMAC 完整性验证 | ✅ |
| Zlib 压缩 | ✅ |
| 流式大文件处理 | ✅ |
| Glob 批量处理 | ✅ |
| 智能子命令检测 | ✅ |
| 密码文件 (`-P`) | ✅ |
| GUI 拖放支持 | ✅ |

## 性能

| 指标 | 值 |
|------|-----|
| 解密速度 | **800 MiB/s** |
| 3.68 GB 文件 | **5-6 秒** |
| 内存占用 | **约 4 MB** |

## 许可证

MIT License

## 免责声明

本项目仅用于合法目的。请确保您有权解密目标文件。开发者不对任何滥用行为负责。
