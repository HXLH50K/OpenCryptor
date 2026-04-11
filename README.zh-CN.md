# OpenCryptor

> [English](README.md)

**兼容 MacPaw Encrypto 的跨平台 .crypto 文件加密解密工具**

[![Rust](https://img.shields.io/badge/Rust-1.70+-orange.svg)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux-green.svg)]()

---

## 简介

OpenCryptor 是一个开源的命令行工具，用于解密由 [MacPaw Encrypto](https://macpaw.com/encrypto) 创建的 `.crypto` 加密文件。

### 为什么需要这个工具？

- **跨平台**: Encrypto 官方只支持 macOS 和 Windows，OpenCryptor 可在任何支持 Rust 的平台上运行
- **命令行友好**: 支持脚本化和批量处理
- **开源透明**: 完全开源，可审计加密实现

---

## 安装

### 从源码编译

```bash
# 克隆仓库
git clone https://github.com/your-username/open-cryptor.git
cd open-cryptor

# 编译
cargo build --release

# 可执行文件位于 target/release/open-cryptor
```

### 依赖

- Rust 1.70+
- 无其他外部依赖

---

## 使用方法

安装后可通过 `open-cryptor`、`ocrypt` 或 `op` 调用（后两者需通过安装脚本创建别名）。

### 智能模式 (无需记忆子命令)

```bash
# 查看文件信息 (无密码 → 自动显示 info)
open-cryptor file.crypto

# 解密文件 (有密码 → 自动解密)
open-cryptor file.crypto -p <password>
```

### 子命令模式 (支持短别名)

```bash
# 查看文件信息
open-cryptor info file.crypto
open-cryptor i file.crypto          # 短别名

# 解密文件
open-cryptor decrypt file.crypto -p <password> -o <output_dir>
open-cryptor d file.crypto -p <password>

# 验证密码
open-cryptor verify file.crypto -p <password>
open-cryptor v file.crypto -p <password>

# 列出文件内容
open-cryptor list file.crypto -p <password>
open-cryptor ls file.crypto -p <password>

# 加密文件 (必须使用 encrypt/e 子命令)
open-cryptor encrypt file.txt -o file.ocrypto -p <password>
open-cryptor e file.txt -o file.ocrypto -p <password>

# 读取密码提示
open-cryptor hint file.crypto
open-cryptor h file.crypto
```

### 使用别名

```bash
# 等价于 open-cryptor (通过安装脚本创建)
ocrypt d file.crypto -p password
op file.crypto -p password           # 最简形式
```

---

## 支持的功能

| 功能 | 状态 |
|------|------|
| AES-128-CBC 解密 | ✅ 支持 |
| AES-192-CBC 解密 | ⏳ 计划中 |
| AES-256-CBC 解密 | ⏳ 计划中 |
| 密码验证 | ✅ 支持 |
| 加密目录解析 | ✅ 支持 |
| Zlib 解压缩 | ✅ 支持 |
| HMAC 验证 | ⏳ 计划中 |
| 多文件归档 | ⏳ 计划中 |
| 流式大文件处理 | ⏳ 计划中 |

---

## 技术细节

### 加密格式

OpenCryptor 实现了 MacPaw Encrypto 的文件格式：

- **Magic Header**: `MPE1` (4 bytes)
- **Locator**: 包含目录位置、Salt、Flags 等元数据
- **密钥派生**: PBKDF2-HMAC-SHA256 (4096 迭代)
- **加密算法**: AES-CBC (128/192/256 位)
- **压缩**: Zlib (可选)

详细格式说明请参考 [设计文档](docs/design-doc.md)。

---

## 开发状态

当前处于 **Phase 1 (CLI 原型)** 已完成，正在进入 **Phase 2 (完整解密库)**。

详细开发计划请参考 [TODO](docs/TODO.md)。

### 已知限制

- 大文件解密时内存占用较高（计划在 Phase 2 优化）
- CPU 利用率未达到最优（计划调查和优化）

---

## 许可证

MIT License

---

## 致谢

- [MacPaw Encrypto](https://macpaw.com/encrypto) - 原始文件格式
- Rust 加密库生态系统

---

## 免责声明

本项目仅用于合法目的。请确保您有权解密目标文件。开发者不对任何滥用行为负责。
