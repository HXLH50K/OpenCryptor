# OpenCryptor

> [中文文档](README.zh-CN.md)

**Cross-platform encryption/decryption tool compatible with MacPaw Encrypto `.crypto` files**

[![Rust](https://img.shields.io/badge/Rust-1.70+-orange.svg)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux-green.svg)]()

---

## Overview

OpenCryptor is an open-source CLI tool for encrypting and decrypting `.crypto` files created by [MacPaw Encrypto](https://macpaw.com/encrypto).

### Why OpenCryptor?

- **Cross-platform**: Encrypto only supports macOS and Windows; OpenCryptor runs on any platform with Rust
- **CLI-friendly**: Scriptable with batch processing support
- **Open source**: Fully auditable encryption implementation

### Compatibility

| Operation | Supported |
|-----------|-----------|
| Encrypto → OpenCryptor (decrypt) | ✅ Fully supported |
| OpenCryptor → OpenCryptor (decrypt) | ✅ Fully supported |
| OpenCryptor → Encrypto (decrypt) | ❌ Not supported |

> OpenCryptor-encrypted `.ocrypto` files cannot be decrypted by MacPaw Encrypto. This is by design (one-way compatibility).

---

## Installation

### Build from Source

```bash
git clone https://github.com/your-username/open-cryptor.git
cd open-cryptor
cargo build --release
# Binary: target/release/open-cryptor (.exe on Windows)
```

### Install with Script (Windows)

```powershell
.\installer\install.ps1
```

This installs `open-cryptor.exe` and creates command aliases `ocrypt` and `op`.

### Requirements

- Rust 1.70+

---

## Usage

### Smart Mode (no subcommand needed)

```bash
# View file info (no password → auto info)
open-cryptor file.crypto

# Decrypt file (with password → auto decrypt)
open-cryptor file.crypto -p <password>
```

### Subcommands (with short aliases)

| Command | Alias | Description |
|---------|-------|-------------|
| `decrypt` | `d` | Decrypt `.crypto` / `.ocrypto` files |
| `encrypt` | `e` | Encrypt files or folders |
| `info` | `i` | View file metadata (no password needed) |
| `list` | `ls` | List archive contents |
| `verify` | `v` | Verify password |
| `hint` | `h` | Read password hint |

```bash
# Decrypt
open-cryptor d file.crypto -p password -o ./output

# Encrypt (must use explicit subcommand)
open-cryptor e document.pdf -o document.ocrypto -p password

# Batch decrypt
open-cryptor d "*.crypto" -p password -o ./output --continue

# View info
open-cryptor i file.crypto

# List contents
open-cryptor ls file.crypto -p password
```

### Command Aliases

After installation, you can use shorter names:

```bash
ocrypt d file.crypto -p password
op file.crypto -p password          # shortest form
```

### Key Options

| Option | Short | Description |
|--------|-------|-------------|
| `--password` | `-p` | Password |
| `--output` | `-o` | Output directory/file |
| `--delete` | `-d` | Delete source after success |
| `--overwrite` | `-f` | Overwrite existing files |
| `--skip` | `-s` | Skip existing files |
| `--continue` | `-c` | Continue on errors (batch mode) |
| `--algorithm` | `-a` | Encryption algorithm: `aes128`/`aes192`/`aes256` |
| `--hint` | `-H` | Password hint (encrypt only) |
| `--compress` | `-z` | Enable zlib compression (encrypt only) |
| `--verbose` | `-v` | Verbose output (stackable: `-vv`, `-vvv`) |
| `--quiet` | `-q` | Suppress non-error output |

---

## Features

| Feature | Status |
|---------|--------|
| AES-128-CBC decrypt/encrypt | ✅ |
| AES-192-CBC decrypt/encrypt | ✅ |
| AES-256-CBC decrypt/encrypt | ✅ |
| Password verification | ✅ |
| Encrypted directory parsing | ✅ |
| Zlib compression/decompression | ✅ |
| HMAC verification | ✅ |
| Streaming large file processing | ✅ |
| Batch file processing | ✅ |
| Smart subcommand detection | ✅ |

---

## Technical Details

### File Format

OpenCryptor implements the MacPaw Encrypto file format:

- **Magic Header**: `MPE1` (4 bytes)
- **Locator**: Contains directory position, salt, flags, and metadata
- **Key Derivation**: PBKDF2-HMAC-SHA256 (4096 iterations)
- **Encryption**: AES-CBC (128/192/256-bit)
- **Compression**: Zlib (optional)

See [Design Document](docs/design-doc.md) for full format specification.

---

## Documentation

- [Design Document](docs/design-doc.md) — File format specification and architecture
- [CLI Design](docs/cli-design.md) — Detailed CLI interface design
- [TODO](docs/TODO.md) — Development roadmap
- [GPU Acceleration Research](docs/gpu-acceleration-research.md) — GPU framework analysis

---

## License

MIT License

---

## Disclaimer

This project is for legitimate use only. Ensure you have the right to decrypt target files. The developers are not responsible for any misuse.
