# OpenCryptor 设计文档 (Design Document)

> **版本**: 1.0  
> **日期**: 2026-01-25  
> **状态**: v1.0.0 Released

---

## 1. 项目目标 (Project Goals)

### 1.1 解决的痛点

| 痛点 | MacPaw Encrypto 现状 | OpenCryptor 方案 |
|------|---------------------|------------------|
| 密码粘贴 | ❌ 禁止粘贴，必须手动输入 | ✅ 支持 Ctrl+V 粘贴 |
| 路径记忆 | ❌ 每次需手动选择输出目录 | ✅ 记忆上次路径 / 默认保存到源目录 |
| 批量处理 | ❌ 只能逐个解密 | ✅ 拖入多文件并行解密 |
| 跨平台 | ❌ 仅 macOS/Windows 官方版 | ✅ Rust 核心，可扩展至 Linux |

### 1.2 兼容性目标

- **解密兼容**: 100% 兼容 MacPaw Encrypto `.crypto` 文件格式
- **加密兼容**: 尽可能生成 MacPaw Encrypto 可解密的文件（需遵循其格式规范）

---

## 2. 技术栈 (Tech Stack)

| 模块 | 选型 | 理由 |
|------|------|------|
| 核心语言 | **Rust** | 内存安全，零成本抽象，AES-NI 硬件加速 |
| GUI 框架 | **Tauri v2** | 轻量（<5MB），原生 WebView，Rust 后端 |
| 前端 UI | **React + TailwindCSS** | 现代化 UI，ShadcnUI 组件库 |
| 加密库 | **RustCrypto (aes, cbc, pbkdf2)** | 纯 Rust，SIMD 优化 |
| 并行处理 | **Rayon** | 数据并行，自动利用多核 |
| 压缩 | **flate2** | zlib 兼容的 deflate 实现 |

---

## 3. 文件格式规范 (File Format Specification)

> ⚠️ **重要**: 以下参数基于 ENCryptor 源码逆向，与原 design doc 假设有重大差异。

### 3.1 整体结构

`.crypto` 是一个**多文件归档格式**（类似 ZIP），而非简单的单文件加密容器：

```
┌─────────────────────────────────────────┐
│ Magic Header: 'MPE1' (4 bytes)          │  ← 文件开头
├─────────────────────────────────────────┤
│ Local File Entry 1                      │
│   ├─ Encrypted Session Key Block        │
│   ├─ Local Header (HDLC)                │
│   └─ Encrypted File Data                │
├─────────────────────────────────────────┤
│ Local File Entry 2...N                  │
├─────────────────────────────────────────┤
│ Central Directory (加密)                │  ← 文件记录 (HDDR)
├─────────────────────────────────────────┤
│ Directory Locator (HLCT)                │  ← Salt, Hint, Flags
├─────────────────────────────────────────┤
│ 'DLSZ' + Locator Size (8 bytes)         │  ← 文件末尾
└─────────────────────────────────────────┘
```

### 3.2 Magic Numbers (Little-Endian)

```rust
const MAGIC_HEADER: &[u8; 4] = b"1EPM";      // 文件头 "MPE1"
const TAG_LOCAL_FILE: &[u8; 4] = b"CLDH";    // "HDLC" Local Header
const TAG_DIRECTORY: &[u8; 4] = b"RDDH";     // "HDDR" Directory Record
const TAG_LOCATOR: &[u8; 4] = b"TCLH";       // "HLCT" Locator
const TAG_LOCATOR_SIZE: &[u8; 4] = b"ZSLD";  // "DLSZ" Size Tag

// Field Tags
const TAG_SALT: &[u8; 4] = b"TLSM";          // "MSLT" Master Salt
const TAG_HINT: &[u8; 4] = b"NHSP";          // "PSHN" Password Hint
const TAG_FLAGS: &[u8; 4] = b"GLFD";         // "DFLG" Directory Flags
```

### 3.3 加密参数 (**关键修正**)

| 参数 | **正确值** | 原 doc 错误值 |
|------|-----------|--------------|
| 算法 | AES-CBC | AES-CBC ✓ |
| 密钥长度 | 128/192/256 bit (可配置) | 256 bit only |
| 密钥派生 | **PBKDF2-HMAC-SHA256** | PBKDF2-HMAC-SHA1 ❌ |
| 迭代次数 | **4,096** | 10,000 或 100,000 ❌ |
| Salt 长度 | 16 bytes | 16 bytes ✓ |
| IV 长度 | 16 bytes | 16 bytes ✓ |
| Padding | PKCS#7 | PKCS#7 ✓ |
| 完整性 | HMAC-SHA256 (可选) | 未提及 |
| 压缩 | zlib deflate (可选) | 未提及 |

```rust
// Rust 常量定义
const PBKDF2_ITERATIONS: u32 = 4096;
const SALT_LENGTH: usize = 16;
const AES_BLOCK_SIZE: usize = 16;
const HMAC_LENGTH: usize = 32;

// 密码验证魔数
const PASSWORD_CHECK_MAGIC: u64 = 0x3145565245534552; // "RESERVE1"
```

### 3.4 两层密钥架构

```
┌──────────────────────────────────────────────────────────┐
│                    Master Key                            │
│  Password + Salt ──PBKDF2──> 16/24/32 bytes             │
└──────────────────────────────────────────────────────────┘
                              │
                              ▼
┌──────────────────────────────────────────────────────────┐
│                   Session Key Block                      │
│  [HMAC Key (16)] + [IV (16)] + [Session Key (16-32)]    │
│  ← 用 Master Key 加密 (Zero IV)                         │
└──────────────────────────────────────────────────────────┘
                              │
                              ▼
┌──────────────────────────────────────────────────────────┐
│                    File Data                             │
│  ← 用 Session Key + IV 加密                              │
└──────────────────────────────────────────────────────────┘
```

### 3.5 Directory Locator 结构 (文件末尾)

```
Offset  Size  Tag/Field
────────────────────────────────────────────────────
0       4     'HLCT'
4       4     'DLVR' (Version Tag)
8       4     Version (0x00000100 = v1.0)
12      4     'DLCT'
16      8     directoryPosition (u64)
24      8     directorySize (u64)
32      8     reserved1 (密码验证用)
40      8     reserved2 (密码验证用)
48      4     'DFLG'
52      4     flags (u32)
...     4     'MSLT'
...     16    Master Salt
...     4     'PSHN'
...     2     Hint Length (u16)
...     N     Hint String (UTF-8)
-8      4     'DLSZ'
-4      4     Locator Total Size (u32)
```

### 3.6 Flags 定义

```rust
const FLAG_ENCRYPT_FILES: u32     = 0x01;  // Bit 0
const FLAG_ENCRYPT_DIRECTORY: u32 = 0x02;  // Bit 1
const FLAG_HMAC_FILES: u32        = 0x04;  // Bit 2
const FLAG_HMAC_DIRECTORY: u32    = 0x08;  // Bit 3
const FLAG_COMPRESS_FILES: u32    = 0x10;  // Bit 4

// AES 密钥长度在 bits 8-15
const FLAG_AES_128: u32 = 0x0100;
const FLAG_AES_192: u32 = 0x0200;
const FLAG_AES_256: u32 = 0x0300;
```

### 3.7 密码验证机制

```rust
// 加密时：生成随机 seed，与魔数 XOR 后加密存储
let seed: u64 = random();
locator.reserved1 = PASSWORD_CHECK_MAGIC ^ seed;  // "RESERVE1" XOR seed
locator.reserved2 = seed;
// 然后用 Master Key 加密 reserved1 + reserved2

// 解密时：解密后验证
let r1 = decrypt(locator.reserved1);
let r2 = decrypt(locator.reserved2);
if (r1 ^ r2) != PASSWORD_CHECK_MAGIC {
    return Err(InvalidPassword);
}
```

---

## 4. 模块设计 (Module Design)

### 4.1 项目结构

```
open-cryptor/
├── src-tauri/
│   ├── src/
│   │   ├── main.rs              # Tauri 入口
│   │   ├── commands.rs          # IPC 命令
│   │   ├── crypto/
│   │   │   ├── mod.rs
│   │   │   ├── kdf.rs           # PBKDF2 密钥派生
│   │   │   ├── aes.rs           # AES-CBC 加解密
│   │   │   └── hmac.rs          # HMAC 验证
│   │   ├── archive/
│   │   │   ├── mod.rs
│   │   │   ├── locator.rs       # Directory Locator 解析
│   │   │   ├── header.rs        # Local/Central Header 解析
│   │   │   └── extractor.rs     # 文件提取
│   │   └── config.rs            # 用户配置 (路径记忆)
│   └── Cargo.toml
├── src/
│   ├── App.tsx
│   ├── components/
│   │   ├── DropZone.tsx         # 拖拽区域
│   │   ├── PasswordInput.tsx    # 密码输入 (支持粘贴)
│   │   ├── FileList.tsx         # 批量文件列表
│   │   └── ProgressBar.tsx      # 解密进度
│   └── hooks/
│       └── useSettings.ts       # 路径记忆
├── package.json
└── tauri.conf.json
```

### 4.2 核心 Rust 模块

#### A. 密钥派生 (`crypto/kdf.rs`)

```rust
use pbkdf2::pbkdf2_hmac;
use sha2::Sha256;

pub fn derive_master_key(
    password: &str,
    salt: &[u8; 16],
    key_bits: u16,  // 128, 192, or 256
) -> Vec<u8> {
    let key_len = (key_bits / 8) as usize;
    let mut key = vec![0u8; key_len];
    
    pbkdf2_hmac::<Sha256>(
        password.as_bytes(),
        salt,
        4096,  // 固定迭代次数
        &mut key,
    );
    
    key
}
```

#### B. Tauri Commands (`commands.rs`)

```rust
#[tauri::command]
pub fn get_file_hint(filepath: String) -> Result<FileInfo, String> {
    // 读取文件末尾，解析 Locator，返回 Hint
}

#[tauri::command]
pub async fn decrypt_files(
    files: Vec<String>,
    password: String,
    output_dir: Option<String>,  // None = 保存到源目录
) -> Result<DecryptResult, String> {
    // Rayon 并行解密
    files.par_iter().map(|f| decrypt_single(f, &password, &output_dir)).collect()
}

#[tauri::command]
pub fn get_last_output_dir() -> Option<String> {
    // 从配置读取上次路径
}

#[tauri::command]
pub fn set_last_output_dir(path: String) {
    // 保存路径到配置
}
```

### 4.3 前端交互流程

```
┌─────────────────────────────────────────────────────────┐
│  1. 用户拖入 .crypto 文件                               │
│     ↓                                                   │
│  2. 调用 get_file_hint() 显示密码提示                   │
│     ↓                                                   │
│  3. 用户输入/粘贴密码                                   │
│     ↓                                                   │
│  4. 选择输出目录 (默认: 上次路径 或 源目录)             │
│     ↓                                                   │
│  5. 点击解密，调用 decrypt_files()                      │
│     ↓                                                   │
│  6. 显示进度条，完成后保存路径                          │
└─────────────────────────────────────────────────────────┘
```

---

## 5. 依赖配置 (Cargo.toml)

```toml
[package]
name = "open-cryptor"
version = "1.0.0"
edition = "2021"

[dependencies]
# Tauri
tauri = { version = "2", features = [] }
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"

# Crypto (修正版依赖)
aes = "0.8"
cbc = "0.1"
pbkdf2 = "0.12"
sha2 = "0.10"          # SHA256 for PBKDF2
hmac = "0.12"

# Utils
byteorder = "1.5"      # 二进制读写
flate2 = "1.0"         # zlib 解压
rayon = "1.8"          # 并行处理
anyhow = "1.0"         # 错误处理
directories = "5.0"    # 配置文件路径

[profile.release]
lto = true
codegen-units = 1
opt-level = 3
```

---

## 6. 开发路线图 (Roadmap)

### Phase 1: CLI 原型 (1-2 周)

**目标**: 验证文件格式解析和解密逻辑

- [ ] 实现 Locator 解析（从文件末尾读取）
- [ ] 实现 PBKDF2-HMAC-SHA256 密钥派生
- [ ] 实现密码验证（RESERVE1 XOR 检查）
- [ ] 实现单文件解密（不含压缩/HMAC）
- [ ] 用真实 `.crypto` 文件测试

### Phase 2: 完整解密库 (1-2 周)

**目标**: 处理所有边界情况

- [ ] 支持 zlib 解压缩
- [ ] 支持 HMAC 验证
- [ ] 支持多文件归档
- [ ] 流式处理大文件（内存 <10MB）
- [ ] Rayon 批量并行解密

### Phase 3: Tauri GUI (1-2 周)

**目标**: 现代化用户界面

- [ ] 初始化 Tauri + React 项目
- [ ] 实现拖拽区域
- [ ] 实现密码输入（支持粘贴）
- [ ] 实现路径记忆
- [ ] 实现批量解密 + 进度显示

### Phase 4: 加密功能 (可选, 2 周)

**目标**: 生成 MacPaw 兼容的加密文件

- [ ] 实现 Session Key 生成
- [ ] 实现 Local Header 写入
- [ ] 实现 Central Directory 写入
- [ ] 实现 Locator 写入
- [ ] 与 MacPaw Encrypto 互操作测试

### Phase 5: 发布 (1 周)

- [ ] Windows 安装包 (MSI/NSIS)
- [ ] 右键菜单集成 "Open with OpenCryptor"
- [ ] 自动更新支持

---

## 7. 参考资料

- ENCryptor 源码: `../ENCryptor/ENCryptor/ENEncryptedArchive.m`
- 加密常量定义: `../ENCryptor/ENCryptor/ENEncryptor.m`
- 文件结构文档: `../ENCryptor/Crypto File Structure.md`
