# Installation

> [中文](installation.zh-CN.md)

## Download

### Pre-built Binaries (Windows x64)

Download the latest release from [Releases](https://github.com/nicekid1/OpenCryptor/releases):

- **`OpenCryptor-x.x.x-windows-x64.zip`** — Portable, just extract and run
- **`OpenCryptor-x.x.x-windows-x64.msi`** — Windows installer (adds to PATH automatically)

### Build from Source

See [Building from Source](building.md) for instructions.

---

## Windows

### Option 1: MSI Installer (Recommended)

1. Download `OpenCryptor-x.x.x-windows-x64.msi`
2. Double-click to install
3. The installer adds `open-cryptor` to your system PATH
4. Open a new terminal and run `open-cryptor --version`

### Option 2: ZIP + Install Script

1. Download and extract `OpenCryptor-x.x.x-windows-x64.zip`
2. Open PowerShell in the extracted folder
3. Run the install script:

```powershell
.\install.ps1
```

This will:
- Copy `open-cryptor.exe` to `%LOCALAPPDATA%\OpenCryptor\` (or `Program Files` if run as admin)
- Create command aliases `ocrypt.cmd` and `op.cmd`
- Add the install directory to your PATH

4. Restart your terminal, then verify:

```bash
open-cryptor --version
ocrypt --version
op --version
```

### Option 3: Manual (Portable)

1. Download and extract the ZIP
2. Place `open-cryptor.exe` anywhere you like
3. Optionally add that location to your PATH

---

## macOS / Linux

> Pre-built binaries are not yet available. Build from source:

```bash
git clone https://github.com/nicekid1/OpenCryptor.git
cd OpenCryptor
cargo build --release
# Binary at: target/release/open-cryptor
```

Optionally copy to a directory in your PATH:

```bash
sudo cp target/release/open-cryptor /usr/local/bin/
```

---

## Command Aliases

After installation, these commands are available:

### CLI

| Command | Description |
|---------|-------------|
| `open-cryptor` | Full name |
| `ocrypt` | Short alias |
| `op` | Ultra-short alias |

### GUI

| Command | Description |
|---------|-------------|
| `open-cryptor-gui` | Launch GUI (full name) |
| `ocryptg` | Launch GUI (short) |
| `opg` | Launch GUI (ultra-short) |

The MSI installer also creates:
- **Desktop shortcut** (optional, default on)
- **Start Menu shortcut** (optional, default on)

On macOS/Linux, set up aliases manually:

```bash
# Add to ~/.bashrc or ~/.zshrc
alias ocrypt='open-cryptor'
alias op='open-cryptor'
```

---

## Uninstall

### Windows (installed via script)

```powershell
# From the install directory, or download uninstall.ps1
.\uninstall.ps1
```

### Windows (MSI)

Use "Add or Remove Programs" in Windows Settings.

### macOS / Linux

```bash
sudo rm /usr/local/bin/open-cryptor
```

---

## Verify Installation

```bash
# Check version
open-cryptor --version

# View help
open-cryptor --help

# Quick test: view info of any .crypto file
open-cryptor file.crypto
```

---

## Next Steps

- [Usage Guide](usage.md) — Learn how to encrypt and decrypt files
- [Building from Source](building.md) — Compile from source code
