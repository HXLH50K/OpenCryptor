# Building from Source

> [中文](building.zh-CN.md)

## Prerequisites

| Tool | Version | Purpose |
|------|---------|---------|
| [Rust](https://www.rust-lang.org/tools/install) | 1.70+ | Compiler |
| [Node.js](https://nodejs.org/) | 18+ | GUI frontend (optional) |
| [WiX Toolset](https://wixtoolset.org/) | 3.x | MSI packaging (optional) |

---

## Build CLI Only

```bash
git clone https://github.com/nicekid1/OpenCryptor.git
cd OpenCryptor

# Debug build
cargo build

# Release build (optimized, recommended)
cargo build --release
```

The binary is at:
- Windows: `target\x86_64-pc-windows-msvc\release\open-cryptor.exe`
- macOS/Linux: `target/release/open-cryptor`

### Run Without Installing

```bash
cargo run --release -- --help
cargo run --release -- info file.crypto
cargo run --release -- d file.crypto -p password -o ./output
```

### Run Tests

```bash
cargo test
```

---

## Build GUI

The GUI uses [Tauri](https://tauri.app/) (Rust backend + React/TypeScript frontend).

### Install Frontend Dependencies

```bash
cd gui
npm install
```

### Development Mode

```bash
# Debug Rust (slower, with debug symbols)
cd gui && npm run tauri dev

# Release Rust (fast, recommended for testing)
cd gui && npm run tauri dev -- --release
```

### Build GUI Installer

```bash
cd gui && npm run tauri build
```

Output: `gui/src-tauri/target/release/bundle/`

---

## Build Release Package

The release script builds the CLI and packages it for distribution:

```powershell
cd installer
.\build-release.ps1
```

This creates:
- `release/OpenCryptor-x.x.x-windows-x64/` — Portable distribution
- `release/OpenCryptor-x.x.x-windows-x64.zip` — ZIP archive
- `release/OpenCryptor-x.x.x-windows-x64.msi` — MSI installer (requires WiX)

---

## Project Structure

```
OpenCryptor/
├── src/                    # CLI + core library (Rust)
│   ├── main.rs             # CLI entry point
│   ├── lib.rs              # Library exports
│   ├── archive.rs          # Decryption engine
│   ├── encryptor.rs        # Encryption engine
│   ├── crypto.rs           # AES/PBKDF2/HMAC primitives
│   ├── locator.rs          # File format locator parser
│   ├── constants.rs        # Magic numbers and flags
│   └── error.rs            # Error types
├── gui/                    # GUI application (Tauri)
│   ├── src/                # React frontend
│   │   ├── App.tsx         # Main UI component
│   │   └── App.css         # Styles
│   └── src-tauri/          # Tauri backend
│       └── src/lib.rs      # Tauri commands
├── docs/                   # Documentation
├── installer/              # Install/uninstall/build scripts
├── tools/                  # Development utilities
├── wix/                    # MSI packaging manifest
├── Cargo.toml              # Rust package config
└── README.md               # Project overview
```

---

## Useful Dev Commands

```bash
# Check compilation without building
cargo check

# Build with all warnings
cargo build --release 2>&1

# Run a specific example
cargo run --release --example aes_mem_test

# Monitor memory usage during decryption
python tools/mem_monitor.py "target/x86_64-pc-windows-msvc/release/open-cryptor.exe d file.crypto -p pass -o ./out"
```

---

## Next Steps

- [Installation](installation.md) — Install the built binary
- [Usage Guide](usage.md) — Learn the CLI commands
