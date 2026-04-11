# 从源码编译

> [English](building.md)

## 前置要求

| 工具 | 版本 | 用途 |
|------|------|------|
| [Rust](https://www.rust-lang.org/tools/install) | 1.70+ | 编译器 |
| [Node.js](https://nodejs.org/) | 18+ | GUI 前端（可选）|
| [WiX Toolset](https://wixtoolset.org/) | 3.x | MSI 打包（可选）|

---

## 仅编译 CLI

```bash
git clone https://github.com/nicekid1/OpenCryptor.git
cd OpenCryptor

# 调试版本
cargo build

# 发布版本（优化，推荐）
cargo build --release
```

可执行文件位于：
- Windows: `target\x86_64-pc-windows-msvc\release\open-cryptor.exe`
- macOS/Linux: `target/release/open-cryptor`

### 不安装直接运行

```bash
cargo run --release -- --help
cargo run --release -- info file.crypto
cargo run --release -- d file.crypto -p password -o ./output
```

### 运行测试

```bash
cargo test
```

---

## 编译 GUI

GUI 使用 [Tauri](https://tauri.app/)（Rust 后端 + React/TypeScript 前端）。

### 安装前端依赖

```bash
cd gui
npm install
```

### 开发模式

```bash
# 调试版 Rust（较慢，带调试符号）
cd gui && npm run tauri dev

# 发布版 Rust（快速，推荐测试用）
cd gui && npm run tauri dev -- --release
```

### 构建 GUI 安装包

```bash
cd gui && npm run tauri build
```

输出: `gui/src-tauri/target/release/bundle/`

---

## 构建发布包

发布脚本编译 CLI 并打包用于分发：

```powershell
cd installer
.\build-release.ps1
```

生成：
- `release/OpenCryptor-x.x.x-windows-x64/` — 便携版
- `release/OpenCryptor-x.x.x-windows-x64.zip` — ZIP 包
- `release/OpenCryptor-x.x.x-windows-x64.msi` — MSI 安装包（需要 WiX）

---

## 项目结构

```
OpenCryptor/
├── src/                    # CLI + 核心库 (Rust)
│   ├── main.rs             # CLI 入口
│   ├── lib.rs              # 库导出
│   ├── archive.rs          # 解密引擎
│   ├── encryptor.rs        # 加密引擎
│   ├── crypto.rs           # AES/PBKDF2/HMAC 密码学原语
│   ├── locator.rs          # 文件格式定位器解析
│   ├── constants.rs        # 魔数和标志位
│   └── error.rs            # 错误类型
├── gui/                    # GUI 应用 (Tauri)
│   ├── src/                # React 前端
│   │   ├── App.tsx         # 主 UI 组件
│   │   └── App.css         # 样式
│   └── src-tauri/          # Tauri 后端
│       └── src/lib.rs      # Tauri 命令
├── docs/                   # 文档
├── installer/              # 安装/卸载/构建脚本
├── tools/                  # 开发工具
├── wix/                    # MSI 打包清单
├── Cargo.toml              # Rust 包配置
└── README.md               # 项目概述
```

---

## 常用开发命令

```bash
# 仅检查编译（不生成二进制）
cargo check

# 带完整警告编译
cargo build --release 2>&1

# 运行指定示例
cargo run --release --example aes_mem_test

# 监控解密时的内存占用
python tools/mem_monitor.py "target/x86_64-pc-windows-msvc/release/open-cryptor.exe d file.crypto -p pass -o ./out"
```

---

## 下一步

- [安装指南](installation.zh-CN.md) — 安装编译好的二进制
- [使用指南](usage.zh-CN.md) — 学习 CLI 命令
