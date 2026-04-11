# 使用指南

> [English](usage.md)

## 快速开始

OpenCryptor 支持**智能模式**：直接传入文件，自动判断操作。

```bash
# 查看文件信息（无需密码）
open-cryptor file.crypto

# 解密（提供密码）
open-cryptor file.crypto -p mypassword

# 加密（需要显式使用 e 子命令）
open-cryptor e secret.pdf -o secret.ocrypto -p mypassword
```

---

## 解密文件

### 基本解密

```bash
open-cryptor d file.crypto -p password
```

默认输出到当前目录。

### 指定输出目录

```bash
open-cryptor d file.crypto -p password -o ./decrypted
```

### 交互式输入密码（推荐）

省略 `-p`，系统会安全地提示输入（密码不会出现在命令历史中）：

```bash
open-cryptor d file.crypto -o ./output
Password: ****
```

### 从文件读取密码

适用于脚本自动化：

```bash
echo "mypassword" > .password
open-cryptor d file.crypto -P .password -o ./output
```

### 环境变量

```bash
export OPEN_CRYPTOR_PASSWORD=mypassword
open-cryptor d file.crypto -o ./output
```

### 批量解密

```bash
# 当前目录所有 .crypto 文件
open-cryptor d "*.crypto" -p password -o ./output

# 递归匹配
open-cryptor d "**/*.crypto" -p password -o ./output

# 解密整个目录中的加密文件
open-cryptor d ./encrypted/ -p password -o ./output

# 遇到错误继续处理（不在第一个失败时停止）
open-cryptor d "*.crypto" -p password -o ./output --continue
```

### 覆盖 / 跳过已存在文件

```bash
# 覆盖已有输出文件
open-cryptor d file.crypto -p password -o ./output -f

# 跳过已存在的文件
open-cryptor d file.crypto -p password -o ./output -s
```

### 解密后删除源文件

```bash
open-cryptor d file.crypto -p password -o ./output --delete
```

---

## 加密文件

### 加密单个文件

```bash
open-cryptor e document.pdf -o document.ocrypto -p password
```

### 加密文件夹

整个文件夹将打包加密为单个 `.ocrypto` 文件：

```bash
open-cryptor e ./my-folder/ -o archive.ocrypto -p password
```

### 选择加密算法

```bash
# AES-128（默认，兼容 Encrypto）
open-cryptor e file.txt -o file.ocrypto -p password -a aes128

# AES-256（更强）
open-cryptor e file.txt -o file.ocrypto -p password -a aes256
```

### 添加密码提示

```bash
open-cryptor e file.txt -o file.ocrypto -p password -H "宠物的名字"
```

### 启用压缩

```bash
open-cryptor e file.txt -o file.ocrypto -p password -z
```

### 加密后删除源文件

```bash
open-cryptor e file.txt -o file.ocrypto -p password --delete
```

> **注意**：OpenCryptor 加密的 `.ocrypto` 文件只能由 OpenCryptor 解密，MacPaw Encrypto 无法解密。这是单向兼容设计。

---

## 查看文件信息

### 查看文件详情（无需密码）

```bash
open-cryptor i file.crypto
```

输出示例：
```
=== Locator Info ===
Version: 0x00000100
Flags: 0x0000011F
  - AES Key: 128-bit
  - Encrypt Files: true
  - Encrypt Directory: true
  - File HMAC: true
  - Directory HMAC: true
  - Compress: true
Hint: "my hint"
```

### 读取密码提示

```bash
open-cryptor h file.crypto
```

### 验证密码（不解密）

```bash
open-cryptor v file.crypto -p password
```

### 列出归档内容

```bash
open-cryptor ls file.crypto -p password
```

---

## 命令参考

### 子命令与别名

| 命令 | 别名 | 说明 |
|------|------|------|
| `decrypt` | `d` | 解密 `.crypto` / `.ocrypto` 文件 |
| `encrypt` | `e` | 加密文件或文件夹为 `.ocrypto` |
| `info` | `i` | 查看文件元数据（无需密码）|
| `list` | `ls` | 列出归档内容 |
| `verify` | `v` | 验证密码正确性 |
| `hint` | `h` | 读取密码提示 |

### 全局选项

| 选项 | 短选项 | 说明 |
|------|--------|------|
| `--verbose` | `-v` | 详细输出（可叠加：`-vv`, `-vvv`）|
| `--quiet` | `-q` | 仅显示错误 |
| `--help` | `-h` | 显示帮助 |
| `--version` | `-V` | 显示版本 |

### 解密选项

| 选项 | 短选项 | 说明 |
|------|--------|------|
| `--password` | `-p` | 密码 |
| `--password-file` | `-P` | 从文件读取密码 |
| `--output` | `-o` | 输出目录（默认：当前目录）|
| `--delete` | `-d` | 解密成功后删除源文件 |
| `--overwrite` | `-f` | 覆盖已有文件 |
| `--skip` | `-s` | 跳过已有文件 |
| `--continue` | `-c` | 批量模式中遇错继续 |

### 加密选项

| 选项 | 短选项 | 说明 |
|------|--------|------|
| `--password` | `-p` | 密码 |
| `--password-file` | `-P` | 从文件读取密码 |
| `--output` | `-o` | 输出 .ocrypto 文件路径（必填）|
| `--algorithm` | `-a` | `aes128` / `aes192` / `aes256`（默认 aes128）|
| `--hint` | `-H` | 密码提示 |
| `--compress` | `-z` | 启用 zlib 压缩 |
| `--delete` | `-d` | 加密成功后删除源文件 |

### 密码优先级

密码按以下顺序解析：

1. `-p` 命令行参数
2. `-P` 密码文件（读取第一行，去除末尾换行）
3. `OPEN_CRYPTOR_PASSWORD` 环境变量
4. 交互式提示（终端连接时）

---

## 退出码

| 代码 | 含义 |
|------|------|
| 0 | 成功 |
| 1 | 一般错误 |
| 4 | 文件格式无效 |
| 5 | IO 错误 |
| 6 | 解密失败 |
| 7 | 部分失败（批量模式）|

---

## GUI 应用

OpenCryptor 包含基于 Tauri 的图形界面。

### 启动

```bash
# 以下任意命令打开 GUI
open-cryptor-gui
ocryptg
opg
```

也可使用桌面 / 开始菜单快捷方式（MSI 安装包创建）。

### 功能

- **主页** 提供加密 / 解密两个入口
- **加密页面**：选择文件，输入密码 + 可选提示，选择输出位置
- **解密页面**：选择 .crypto/.ocrypto 文件，验证密码，查看归档内容，解密
- **拖放支持**（解密页面）
- **实时进度条**，按块更新
- **输出目录** 自动设置为输入文件所在目录

---

## 下一步

- [安装指南](installation.zh-CN.md) — 下载和安装
- [从源码编译](building.zh-CN.md) — 编译和开发
