# 安装指南

> [English](installation.md)

## 下载

### 预编译二进制 (Windows x64)

从 [Releases](https://github.com/nicekid1/OpenCryptor/releases) 下载最新版本:

- **`OpenCryptor-x.x.x-windows-x64.zip`** — 免安装版，解压即用
- **`OpenCryptor-x.x.x-windows-x64.msi`** — Windows 安装包（自动添加 PATH）

### 从源码编译

参见 [从源码编译](building.zh-CN.md)。

---

## Windows

### 方式一：MSI 安装包（推荐）

1. 下载 `OpenCryptor-x.x.x-windows-x64.msi`
2. 双击安装
3. 安装程序自动将 `open-cryptor` 添加到系统 PATH
4. 打开新终端，运行 `open-cryptor --version`

### 方式二：ZIP + 安装脚本

1. 下载并解压 `OpenCryptor-x.x.x-windows-x64.zip`
2. 在解压目录打开 PowerShell
3. 运行安装脚本：

```powershell
.\install.ps1
```

安装脚本会：
- 将 `open-cryptor.exe` 复制到 `%LOCALAPPDATA%\OpenCryptor\`（管理员模式下安装到 Program Files）
- 创建命令别名 `ocrypt.cmd` 和 `op.cmd`
- 将安装目录添加到 PATH

4. 重启终端后验证：

```bash
open-cryptor --version
ocrypt --version
op --version
```

### 方式三：免安装（便携版）

1. 下载并解压 ZIP
2. 将 `open-cryptor.exe` 放到任意位置
3. 可选：将该位置添加到 PATH

---

## macOS / Linux

> 暂无预编译版本，请从源码编译：

```bash
git clone https://github.com/nicekid1/OpenCryptor.git
cd OpenCryptor
cargo build --release
# 可执行文件: target/release/open-cryptor
```

可选：复制到 PATH 目录中：

```bash
sudo cp target/release/open-cryptor /usr/local/bin/
```

---

## 命令别名

安装后，以下命令可用：

### CLI 命令行

| 命令 | 说明 |
|------|------|
| `open-cryptor` | 完整名称 |
| `ocrypt` | 短别名 |
| `op` | 超短别名 |

### GUI 图形界面

| 命令 | 说明 |
|------|------|
| `open-cryptor-gui` | 启动 GUI（完整名称）|
| `ocryptg` | 启动 GUI（短）|
| `opg` | 启动 GUI（超短）|

MSI 安装包还会创建：
- **桌面快捷方式**（可选，默认开启）
- **开始菜单快捷方式**（可选，默认开启）

macOS/Linux 下可手动设置别名：

```bash
# 添加到 ~/.bashrc 或 ~/.zshrc
alias ocrypt='open-cryptor'
alias op='open-cryptor'
```

---

## 卸载

### Windows（脚本安装）

```powershell
.\uninstall.ps1
```

### Windows（MSI）

在 Windows 设置 → 应用 → 已安装应用 中卸载。

### macOS / Linux

```bash
sudo rm /usr/local/bin/open-cryptor
```

---

## 验证安装

```bash
# 检查版本
open-cryptor --version

# 查看帮助
open-cryptor --help

# 快速测试：查看任意 .crypto 文件信息
open-cryptor file.crypto
```

---

## 下一步

- [使用指南](usage.zh-CN.md) — 学习如何加密和解密文件
- [从源码编译](building.zh-CN.md) — 编译源代码
