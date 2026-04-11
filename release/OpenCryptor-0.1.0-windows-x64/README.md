# OpenCryptor

> [中文文档](README.zh-CN.md)

**Cross-platform encryption/decryption tool compatible with MacPaw Encrypto `.crypto` files**

[![Rust](https://img.shields.io/badge/Rust-1.70+-orange.svg)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux-green.svg)]()

---

## Why OpenCryptor?

- **Cross-platform** — Encrypto only supports macOS/Windows; OpenCryptor runs anywhere Rust compiles
- **CLI + GUI** — Scriptable command-line tool with an optional graphical interface
- **Smart mode** — Just pass a file: auto-detects whether to show info or decrypt
- **Fast** — 800 MiB/s decrypt speed, 3.68 GB file in 5 seconds, ~4 MB memory
- **Open source** — Fully auditable encryption implementation

## Quick Start

```bash
# View file info (no password needed)
open-cryptor file.crypto

# Decrypt
open-cryptor file.crypto -p password

# Encrypt
open-cryptor e secret.pdf -o secret.ocrypto -p password
```

Short aliases after installation: `ocrypt`, `op`

```bash
op file.crypto -p password      # shortest form
```

## Compatibility

| Operation | Supported |
|-----------|:---------:|
| Encrypto → OpenCryptor (decrypt) | ✅ |
| OpenCryptor → OpenCryptor | ✅ |
| OpenCryptor → Encrypto | ❌ |

> `.ocrypto` files created by OpenCryptor cannot be opened by MacPaw Encrypto (one-way compatibility by design).
(Yeah, I tried but can't. So let's leave it at that.)

## Documentation

| Document | Description |
|----------|-------------|
| **[Installation](docs/installation.md)** | Download, install, set up aliases |
| **[Usage Guide](docs/usage.md)** | Decrypt, encrypt, batch processing, all options |
| **[Building from Source](docs/building.md)** | Compile CLI and GUI, project structure |
| [Design Document](docs/design-doc.md) | File format specification and architecture |
| [CLI Design](docs/cli-design.md) | Detailed CLI interface design |
| [Development TODO](docs/TODO.md) | Roadmap and task tracking |
| [GPU Research](docs/gpu-acceleration-research.md) | GPU acceleration analysis |

## Features

| Feature | Status |
|---------|:------:|
| AES-128/192/256-CBC encrypt & decrypt | ✅ |
| PBKDF2-HMAC-SHA256 key derivation | ✅ |
| HMAC integrity verification | ✅ |
| Zlib compression | ✅ |
| Streaming large file processing | ✅ |
| Batch file processing with glob | ✅ |
| Smart subcommand detection | ✅ |
| Password file (`-P`) | ✅ |
| GUI with drag & drop | ✅ |

## Performance

| Metric | Value |
|--------|-------|
| Decrypt speed | **800 MiB/s** |
| 3.68 GB file | **5-6 seconds** |
| Memory usage | **~4 MB** |

## License

MIT License

## Disclaimer

This project is for legitimate use only. Ensure you have the right to decrypt target files. The developers are not responsible for any misuse.
