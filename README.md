# OpenCryptor

> [中文文档](README.zh-CN.md)

**Cross-platform encryption/decryption tool compatible with MacPaw Encrypto `.crypto` files**

[![Rust](https://img.shields.io/badge/Rust-1.70+-orange.svg)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows-blue.svg)]()

---

> **Note**: Pre-built binaries are currently Windows-only (the author's daily driver). The code is cross-platform Rust — macOS/Linux users can [build from source](docs/building.md). Contributions for other platforms are welcome!

## Why OpenCryptor?

- **Cross-platform** — Written in Rust; pre-built for Windows, buildable anywhere
- **CLI + GUI** — Scriptable command-line tool with an optional graphical interface
- **Fast** — 800 MiB/s decrypt speed on i5-12400, 3.68 GB file in 5 seconds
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

Benchmarked on Intel i5-12400, decrypting a 3.68 GB `.crypto` file:

| Metric | OpenCryptor | Encrypto (reference) |
|--------|:-----------:|:--------------------:|
| Decrypt speed | **800 MiB/s** | ~50 MiB/s |
| 3.68 GB file | **5-6 seconds** | ~70 seconds |
| Memory usage | Proportional to file | Low, constant |

> OpenCryptor trades memory for speed — it streams through a 1 MB buffer, but OS file cache may grow with file size. Encrypto uses smaller buffers and is more memory-conservative but significantly slower.

## License

MIT License

## Acknowledgments

- [MacPaw ENCryptor](https://github.com/MacPaw/ENCryptor) (Apache 2.0) — Original `.crypto` file format reference. OpenCryptor is a clean-room Rust implementation; no source code was copied.
- [MacPaw Encrypto](https://macpaw.com/encrypto) — The original desktop application

## Disclaimer

This project is for legitimate use only. Ensure you have the right to decrypt target files. The developers are not responsible for any misuse.
