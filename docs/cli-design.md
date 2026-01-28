# OpenCryptor CLI 设计文档

> **版本**: 2.2
> **日期**: 2026-01-28
> **状态**: ✅ 已实现

---

## 1. 背景

OpenCryptor 是一个兼容 MacPaw Encrypto `.crypto` 文件格式的跨平台加密解密工具。

### 1.1 文件格式

| 格式 | 扩展名 | 说明 |
|------|--------|------|
| **Encrypto 格式** | `.crypto` | MacPaw Encrypto 生成的加密文件 |
| **OpenCryptor 格式** | `.ocrypto` | OpenCryptor 加密生成的文件 |

### 1.2 兼容性

| 操作 | 支持 |
|------|------|
| **Encrypto → OpenCryptor 解密** | ✅ 完全支持 |
| **OpenCryptor → OpenCryptor 解密** | ✅ 完全支持 |
| **OpenCryptor → Encrypto 解密** | ❌ 不支持 |

> **注意**: 使用 OpenCryptor 加密的 `.ocrypto` 文件无法用 MacPaw Encrypto 解密。这是单向兼容设计。

### 1.3 历史问题

当前 CLI 已实现基本功能（info、decrypt、list、verify），但存在以下不足：

- 参数命名不够标准（如 `-o` 应同时支持 `-O` 和 `--output`）
- 缺少解密后删除原文件的选项
- 不支持静默模式和详细输出
- 不支持批量处理多个文件
- 没有完善的错误退出码

---

## 2. 设计目标

| 目标 | 说明 |
|------|------|
| **标准化** | 遵循 POSIX/GNU 命令行风格，支持短选项和长选项 |
| **完整性** | 支持所有常见操作：加密、解密、信息查看、验证 |
| **安全性** | 支持解密后删除原文件 |
| **可脚本化** | 支持静默模式、明确的退出码、可解析的输出格式 |
| **批量处理** | 支持多文件输入和通配符 |

---

## 3. 命令行接口设计

### 3.1 主命令结构

```
open-cryptor <COMMAND> [OPTIONS]
```

### 3.2 全局选项

| 选项 | 短选项 | 说明 | 默认值 |
|------|--------|------|--------|
| `--help` | `-h` | 显示帮助信息 | - |
| `--version` | `-V` | 显示版本信息 | - |
| `--verbose` | `-v` | 详细输出（可叠加 -vv, -vvv） | 关闭 |
| `--quiet` | `-q` | 静默模式，只输出错误 | 关闭 |
| `--color <WHEN>` | - | 输出颜色控制：auto/always/never | auto |

### 3.3 输入文件模式 (重要)

`-i`/`--input` 参数接受**单个字符串**，可以是：

| 模式 | 示例 | 说明 |
|------|------|------|
| 单个文件 | `-i secret.crypto` | 解密单个文件 |
| 通配符 | `-i "*.crypto"` | 当前目录所有 .crypto 文件 |
| **目录** | `-i ./dir1/` 或 `-i ./dir1` | **自动读取目录中所有 `.crypto` 和 `.ocrypto` 文件** |
| 递归通配符 | `-i "**/*.crypto"` | 递归所有子目录 |
| 目录通配符 | `-i "./dir1/dir2/**/*.crypto"` | 指定目录下递归 |

**注意**:
- 使用通配符时建议用引号包裹，避免 Shell 提前展开
- 程序内部使用 `glob` 库解析通配符
- 如果不使用引号，Shell 会展开通配符，程序接收到的是多个文件路径
- **目录模式自动匹配两种扩展名**: 指定目录时（如 `-i test/`），自动查找所有 `.crypto` 和 `.ocrypto` 文件
- -i 接受 `.crypto` 或 `.ocrypto` 文件作为输入
- 如果 -i 接受多个文件, 此时会对所有文件应用-p 接受的密码, 也就是说不支持一条命令解压多个密码不同的文件

### 3.4 子命令

#### 3.4.1 `decrypt` - 解密文件

```bash
open-cryptor decrypt -i <PATTERN> [OPTIONS]
```

| 选项 | 短选项 | 说明 | 默认值 |
|------|--------|------|--------|
| `--input <PATTERN>` | `-i` | 输入文件（单个文件名或 glob 模式） | **必需** |
| `--password <PWD>` | `-p` | 密码（不推荐，密码会留在历史记录） | - |
| `--password-file <FILE>` | `-P` | 从文件读取密码 | 预留, 暂时不实现, 抛出not implement |
| `--output <DIR>` | `-o`, `-O` | 输出目录 | `.`（当前目录） |
| `--delete` | `-d` | 解密成功后删除原文件 | 不删除 |
| `--overwrite` | `-f` | 覆盖已存在的文件 | 提示 |
| `--skip` | `-s` | 跳过已存在的文件 | - |
| `--continue` | `-c` | 遇到错误继续处理其他文件 | 遇错停止 |
| `--progress` | - | 显示进度条 | TTY 时自动 |
| `--no-progress` | - | 禁用进度条 | - |

**默认行为**:
- 未指定 `-o`/`--output` 时，解密后的文件输出到**当前工作目录** (`.`)
- 输入必须通过 `-i` 参数指定

**示例**:

```bash
# 解密单个文件（交互式输入密码）
open-cryptor decrypt -i secret.crypto

# 指定密码和输出目录
open-cryptor decrypt -i secret.crypto -p mypassword -o ./output

# 解密后删除原文件
open-cryptor decrypt -i secret.crypto -p pass --delete

# 批量解密当前目录所有 .crypto 文件
open-cryptor decrypt -i "*.crypto" -p pass -o ./output

# 递归解密所有子目录
open-cryptor decrypt -i "**/*.crypto" -p pass -o ./output --delete

# 解密指定目录下的文件
open-cryptor decrypt -i "./encrypted/**/*.crypto" -p pass -o ./output

# 从密码文件读取（适合脚本）
open-cryptor decrypt -i secret.crypto -P ~/.crypto-password -o ./output

# 批量解密，遇错继续
open-cryptor decrypt -i "*.crypto" -p pass --continue
```

#### 3.4.2 `encrypt` - 加密文件

```bash
open-cryptor encrypt -i <PATH> -o <OUTPUT> -p <PASSWORD> [OPTIONS]
```

| 选项 | 短选项 | 说明 | 默认值 |
|------|--------|------|--------|
| `--input <PATH>` | `-i` | 输入文件或文件夹（**单个路径，不支持通配符**） | **必需** |
| `--output <FILE>` | `-o`, `-O` | 输出的 `.ocrypto` 文件路径 | **必需** |
| `--password <PWD>` | `-p` | 密码 | - |
| `--password-file <FILE>` | `-P` | 从文件读取密码 | 预留，暂不实现 |
| `--algorithm <ALG>` | `-a` | 加密算法：`aes128`/`aes192`/`aes256` | `aes128` |
| `--hint <TEXT>` | `-H` | 密码提示 | 无 |
| `--compress` | `-z` | 启用 zlib 压缩 | 不压缩 |
| `--delete` | `-d` | 加密成功后删除原文件/文件夹 | 不删除 |
| `--progress` | - | 显示进度条 | TTY 时自动 |
| `--no-progress` | - | 禁用进度条 | - |

**加密算法选项**:

| 值 | 说明 | 备注 |
|----|------|------|
| `aes128` | AES-128-CBC（128 位密钥） | 默认选项 |
| `aes192` | AES-192-CBC（192 位密钥） | - |
| `aes256` | AES-256-CBC（256 位密钥） | - |

> **重要**: OpenCryptor 加密生成的 `.ocrypto` 文件**无法**被 MacPaw Encrypto 解密。这是单向兼容设计。

**输入模式**:

| 输入类型 | 示例 | 输出 |
|----------|------|------|
| 单个文件 | `-i report.pdf` | 加密单个文件 |
| 文件夹 | `-i ./Documents/` | 将整个文件夹打包加密为单个 `.ocrypto` 文件 |

**为什么不支持通配符?**

加密操作与解密不同：
- **解密**: 多个 `.crypto/.ocrypto` 文件 → 多个输出目录（可批量）
- **加密**: 多个文件 → **一个** `.ocrypto` 文件（归档）

如果需要批量加密多个独立文件为多个 `.ocrypto` 文件，应使用脚本循环调用。

**示例**:

```bash
# 加密单个文件
open-cryptor encrypt -i report.pdf -o report.ocrypto -p mypass

# 使用 AES-256 加密
open-cryptor encrypt -i report.pdf -o report.ocrypto -p mypass -a aes256

# 加密文件夹
open-cryptor encrypt -i ./Documents/ -o docs.ocrypto -p mypass

# 带密码提示和压缩
open-cryptor encrypt -i data.xlsx -o data.ocrypto -p secret -H "公司名称" --compress

# 使用 AES-256 + 压缩 + 提示
open-cryptor encrypt -i sensitive.doc -o sensitive.ocrypto -p pass -a aes256 -z -H "银行密码"

# 加密后删除原文件
open-cryptor encrypt -i sensitive.doc -o sensitive.ocrypto -p pass --delete

# 交互式输入密码
open-cryptor encrypt -i ./project/ -o project.ocrypto
```

**输出文件命名建议**:

推荐使用 `.ocrypto` 扩展名以区分 OpenCryptor 加密的文件：
- `-o report.ocrypto` → `report.ocrypto`

#### 3.4.3 `hint` - 读取密码提示

```bash
open-cryptor hint -i <PATTERN> [-o <FILE>]
```

| 选项 | 短选项 | 说明 | 默认值 |
|------|--------|------|--------|
| `--input <PATTERN>` | `-i` | 输入文件（单个文件名或 glob 模式） | **必需** |
| `--output <FILE>` | `-o` | 输出到文件 | 不指定则输出到控制台 |

**输出格式**: `<filename>: <hint>`，每行一个文件

**行为**:
- 未指定 `-o`: 输出到控制台（stdout）
- 指定 `-o`: 仅输出到文件，控制台打印操作通知

**示例**:

```bash
# 单个文件（输出到控制台）
open-cryptor hint -i secret.crypto
# 输出: secret.crypto: 我的生日

# 多个文件（输出到控制台）
open-cryptor hint -i "*.crypto"
# 输出:
# secret1.crypto: 我的生日
# secret2.crypto: 公司名称
# secret3.crypto: (无提示)

# 输出到文件
open-cryptor hint -i "*.crypto" -o hints.txt
# 控制台输出: ✅ 已将 3 个文件的 hint 写入 hints.txt
# hints.txt 内容:
# secret1.crypto: 我的生日
# secret2.crypto: 公司名称
# secret3.crypto: (无提示)
```

**实现说明**:

```rust
fn cmd_hint(input: &str, output: Option<&Path>) -> Result<()> {
    let files = expand_input_pattern(input)?;
    let mut lines = Vec::new();
    
    for file in &files {
        let (hint, _) = read_hint(file)?;
        let hint_display = if hint.is_empty() { "(无提示)".to_string() } else { hint };
        lines.push(format!("{}: {}", file.display(), hint_display));
    }
    
    if let Some(output_path) = output {
        std::fs::write(output_path, lines.join("\n") + "\n")?;
        println!("✅ 已将 {} 个文件的 hint 写入 {}", files.len(), output_path.display());
    } else {
        for line in &lines {
            println!("{}", line);
        }
    }
    
    Ok(())
}
```

#### 3.4.4 `info` - 查看文件详细信息

```bash
open-cryptor info -i <PATTERN>
```

| 选项 | 短选项 | 说明 |
|------|--------|------|
| `--input <PATTERN>` | `-i` | 输入文件 |
| `--json` | `-j` | 输出 JSON 格式 |

**输出示例**:

```
文件: secret.crypto
格式: MPE1 v1.0
加密: AES-256-CBC
压缩: zlib
密码提示: "我的生日"
文件数量: 3
总大小: 15.2 MB
```

**JSON 输出**:

```json
{
  "file": "secret.crypto",
  "format_version": "1.0",
  "encryption": "AES-256-CBC",
  "compression": true,
  "hint": "我的生日",
  "file_count": 3,
  "total_size": 15937024
}
```

#### 3.4.5 `list` - 列出归档内容

```bash
open-cryptor list -i <FILE> -p <PASSWORD>
```

| 选项 | 短选项 | 说明 |
|------|--------|------|
| `--input <FILE>` | `-i` | 输入文件（仅支持单个文件） |
| `--password <PWD>` | `-p` | 密码 |
| `--password-file <FILE>` | `-P` | 从文件读取密码 |
| `--json` | `-j` | 输出 JSON 格式 |
| `--long` | `-l` | 详细格式（类似 ls -l） |

**输出示例**:

```
文件列表 (3 个条目):
类型  原始大小        加密大小        名称
────  ────────────    ────────────    ────────────────────
📁                                    /Documents
📄    10.5 MB         10.5 MB         /Documents/report.pdf
📄    4.7 MB          3.8 MB          /Documents/data.xlsx
```

#### 3.4.6 `verify` - 验证密码

```bash
open-cryptor verify -i <PATTERN> -p <PASSWORD>
```

| 选项 | 短选项 | 说明 |
|------|--------|------|
| `--input <PATTERN>` | `-i` | 输入文件 |
| `--password <PWD>` | `-p` | 密码 |
| `--password-file <FILE>` | `-P` | 从文件读取密码 |

**退出码**:
- `0` - 密码正确（所有文件）
- `1` - 密码错误（任一文件）
- `2` - 文件不存在或格式错误

---

## 4. 退出码规范

| 退出码 | 含义 |
|--------|------|
| 0 | 成功 |
| 1 | 一般错误 / 密码错误 |
| 2 | 命令行参数错误 |
| 3 | 文件不存在 |
| 4 | 无效的文件格式 |
| 5 | IO 错误 |
| 6 | 解密失败 |
| 7 | 部分文件处理失败（批量模式） |

---

## 5. 密码输入方式

按优先级顺序：

1. **命令行参数** `-p <PASSWORD>` - 方便但不安全
2. **密码文件** `-P <FILE>` - 适合脚本
3. **环境变量** `OPEN_CRYPTOR_PASSWORD` - 适合 CI/CD
4. **交互式输入** - 最安全，支持隐藏输入

```rust
fn get_password(cli: &DecryptArgs) -> Result<String> {
    if let Some(ref p) = cli.password {
        return Ok(p.clone());
    }
    if let Some(ref f) = cli.password_file {
        return Ok(std::fs::read_to_string(f)?.lines().next().unwrap_or("").to_string());
    }
    if let Ok(p) = std::env::var("OPEN_CRYPTOR_PASSWORD") {
        return Ok(p);
    }
    // 交互式输入
    eprint!("Password: ");
    rpassword::read_password()
        .map_err(|e| CryptoError::Io(e))
}
```

---

## 6. 删除原文件

`--delete` / `-d` 选项：解密成功后删除原 `.crypto` 文件。

```rust
fn delete_source_file(path: &Path) -> std::io::Result<()> {
    std::fs::remove_file(path)
}
```

**注意**: 仅在解密成功后删除原文件。

---

## 7. 批量处理

### 7.1 Glob 模式

通过 `-i` 参数的 glob 模式处理多个文件：

```bash
# 当前目录所有 .crypto 文件
open-cryptor decrypt -i "*.crypto" -p pass

# 递归所有子目录（使用 ** 模式）
open-cryptor decrypt -i "**/*.crypto" -p pass

# 指定目录下递归
open-cryptor decrypt -i "./encrypted/**/*.crypto" -p pass

# 特定目录下的文件
open-cryptor decrypt -i "./backup/*.crypto" -p pass
```

### 7.2 错误处理

- **默认**: 遇到错误停止
- **`--continue` / `-c`**: 遇到错误继续处理其他文件
- **退出码 7**: 部分文件失败（使用 `--continue` 时）

### 7.3 实现说明

程序内部使用 `glob` crate 解析通配符模式：

```rust
use glob::glob;

fn expand_input_pattern(pattern: &str) -> Result<Vec<PathBuf>> {
    let paths: Vec<PathBuf> = glob(pattern)
        .map_err(|e| CryptoError::InvalidPattern(e.to_string()))?
        .filter_map(|r| r.ok())
        .filter(|p| p.is_file())
        .collect();
    
    if paths.is_empty() {
        return Err(CryptoError::NoFilesMatched(pattern.to_string()));
    }
    
    Ok(paths)
}
```

---

## 8. 进度显示

### 8.1 单文件

```
正在解密: secret.crypto
[████████████░░░░░░░░] 60% (6.5/10.8 MB) 650 MB/s ETA: 0:07
```

### 8.2 多文件

```
总进度: [████████░░░░░░░░░░░░] 40% (4/10 文件)
当前: [████████████░░░░░░░░] 60% report.pdf.crypto
```

---

## 9. 依赖更新

```toml
[dependencies]
# 新增
rpassword = "7.0"      # 隐藏密码输入
glob = "0.3"           # glob 模式匹配
```

---

## 10. 实现计划

### Phase 2.1.1: 基础增强 ✅

- [x] 重构 CLI 参数结构（使用 `-i` 作为必需参数）
- [x] 添加 `-O` 作为 `-o` 的别名
- [x] 实现 `--delete` 普通删除
- [x] 实现交互式密码输入（rpassword）
- [x] 添加 `hint` 子命令
- [x] 完善帮助信息和版本显示

### Phase 2.1.2: 批量和脚本支持 ✅

- [x] 实现 glob 模式匹配（`glob` crate）
- [ ] 实现 `--password-file` (预留接口)
- [ ] 实现环境变量密码读取 (预留)
- [x] 定义和实现退出码
- [x] 实现 `--quiet` 静默模式
- [ ] 实现 `--continue` 批量错误处理 (预留)

### Phase 2.1.3: 加密功能 ✅

- [x] 实现 `encrypt` 子命令
- [x] 支持 AES-128/192/256 加密算法选择 (`-a`)
- [x] 支持密码提示 (`-H`)
- [x] 支持加密后删除原文件 (`--delete`)
- [ ] 压缩模式 (`-z`) - 需进一步调试

### Phase 2.1.4: 高级功能 (待实现)

- [ ] 实现 `--json` 输出格式
- [ ] 实现 `--overwrite` 和 `--skip`

---

## 11. 兼容性

**注意**: 新版 CLI 与旧版不完全兼容，主要变化：

| 旧版 | 新版 | 说明 |
|------|------|------|
| `decrypt <FILE>` | `decrypt -i <FILE>` | 输入文件必须使用 `-i` |
| `info <FILE>` | `info -i <FILE>` | 输入文件必须使用 `-i` |
| 无 | `encrypt -i <FILE> -o <OUT>` | 新增 encrypt 子命令 |
| 无 | `hint -i <FILE>` | 新增 hint 子命令 |

---

## 12. 示例用法总结

### 12.1 加密

```bash
# 加密单个文件
open-cryptor encrypt -i report.pdf -o report.crypto -p mypass

# 加密文件夹
open-cryptor encrypt -i ./Documents/ -o docs.crypto -p mypass

# 带密码提示和压缩
open-cryptor encrypt -i data.xlsx -o data.crypto -p secret -H "公司名称" --compress

# 加密后删除原文件
open-cryptor encrypt -i sensitive.doc -o sensitive.crypto -p pass --delete
```

### 12.2 解密

```bash
# 解密单个文件（交互式输入密码）
open-cryptor decrypt -i secret.crypto

# 指定密码和输出目录
open-cryptor decrypt -i secret.crypto -p mypass -o ./output

# 解密后删除原文件
open-cryptor decrypt -i secret.crypto -p mypass --delete

# 批量解密当前目录
open-cryptor decrypt -i "*.crypto" -p pass -o ./output

# 递归解密所有子目录
open-cryptor decrypt -i "**/*.crypto" -p pass -o ./output --delete

# 脚本模式：静默、使用环境变量密码
OPEN_CRYPTOR_PASSWORD=secret open-cryptor decrypt -i "*.crypto" -q
```

### 12.3 其他命令

```bash
# 读取密码提示
open-cryptor hint -i secret.crypto

# 批量读取提示并保存到文件
open-cryptor hint -i "*.crypto" -o hints.txt

# 查看文件信息
open-cryptor info -i secret.crypto

# 验证密码
open-cryptor verify -i secret.crypto -p mypass && echo "密码正确"

# 列出归档内容
open-cryptor list -i secret.crypto -p mypass
```

---

## 13. 设计决策记录

### 已确认的决策

| 问题 | 决策 | 备注 |
|------|------|------|
| `-i` 参数设计 (decrypt) | 接受单个 glob 模式字符串 | 支持批量解密 |
| `-i` 参数设计 (encrypt) | 单个文件或文件夹，**不支持通配符** | 加密为单个归档 |
| glob 展开 | 程序内部处理 | 使用 `glob` crate |
| 密码文件权限 | 不检查，读取失败就跳过 | `-P` 暂不实现，预留入口 |
| hint 输出格式 | `<filename>: <hint>` | 每行一个文件 |
| hint 输出目标 | 支持 `-o` 输出到文件 | 不指定则打印到控制台 |
| 文件夹输入 (decrypt) | `-i ./dir/` 等价于 `-i "./dir/*.crypto"` | 非递归 |
| 文件夹输入 (encrypt) | 将整个文件夹打包加密 | 生成单个 .crypto 文件 |
| 无后缀文件 | 支持，视为 .crypto 文件处理 | 文件夹模式不适用 |
| encrypt 不支持通配符 | 正确 | 加密多个独立文件应使用脚本循环 |

### 待确认

- [ ] 退出码定义是否完整？

---

*文档编写: Claude | 日期: 2026-01-27*
