# Usage Guide

> [中文](usage.zh-CN.md)

## Quick Start

OpenCryptor has a **smart mode**: just pass a file and it figures out what to do.

```bash
# View file info (no password needed)
open-cryptor file.crypto

# Decrypt (provide password)
open-cryptor file.crypto -p mypassword

# Encrypt (requires explicit 'e' subcommand)
open-cryptor e secret.pdf -o secret.ocrypto -p mypassword
```

---

## Decrypting Files

### Basic Decryption

```bash
open-cryptor d file.crypto -p password
```

Output goes to the current directory by default.

### Specify Output Directory

```bash
open-cryptor d file.crypto -p password -o ./decrypted
```

### Interactive Password (Recommended)

Omit `-p` to be prompted securely (password won't appear in shell history):

```bash
open-cryptor d file.crypto -o ./output
Password: ****
```

### Password from File

For scripts and automation:

```bash
echo "mypassword" > .password
open-cryptor d file.crypto -P .password -o ./output
```

### Environment Variable

```bash
export OPEN_CRYPTOR_PASSWORD=mypassword
open-cryptor d file.crypto -o ./output
```

### Batch Decryption

```bash
# All .crypto files in current directory
open-cryptor d "*.crypto" -p password -o ./output

# Recursive glob
open-cryptor d "**/*.crypto" -p password -o ./output

# All files in a directory
open-cryptor d ./encrypted/ -p password -o ./output

# Continue on errors (don't stop at first failure)
open-cryptor d "*.crypto" -p password -o ./output --continue
```

### Overwrite / Skip Existing

```bash
# Overwrite existing output files
open-cryptor d file.crypto -p password -o ./output -f

# Skip files that already exist
open-cryptor d file.crypto -p password -o ./output -s
```

### Delete Source After Decryption

```bash
open-cryptor d file.crypto -p password -o ./output --delete
```

---

## Encrypting Files

### Encrypt a File

```bash
open-cryptor e document.pdf -o document.ocrypto -p password
```

### Encrypt a Folder

The entire folder is archived into a single `.ocrypto` file:

```bash
open-cryptor e ./my-folder/ -o archive.ocrypto -p password
```

### Choose Algorithm

```bash
# AES-128 (default, compatible with Encrypto)
open-cryptor e file.txt -o file.ocrypto -p password -a aes128

# AES-256 (stronger)
open-cryptor e file.txt -o file.ocrypto -p password -a aes256
```

### Add Password Hint

```bash
open-cryptor e file.txt -o file.ocrypto -p password -H "first pet's name"
```

### Enable Compression

```bash
open-cryptor e file.txt -o file.ocrypto -p password -z
```

### Delete Source After Encryption

```bash
open-cryptor e file.txt -o file.ocrypto -p password --delete
```

> **Note**: OpenCryptor-encrypted `.ocrypto` files can only be decrypted by OpenCryptor, not by MacPaw Encrypto. This is one-way compatibility.

---

## Inspecting Files

### View File Info (No Password Needed)

```bash
open-cryptor i file.crypto
```

Output:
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

### Read Password Hint

```bash
open-cryptor h file.crypto
```

### Verify Password (Without Decrypting)

```bash
open-cryptor v file.crypto -p password
```

### List Archive Contents

```bash
open-cryptor ls file.crypto -p password
```

---

## Command Reference

### Subcommands & Aliases

| Command | Alias | Description |
|---------|-------|-------------|
| `decrypt` | `d` | Decrypt `.crypto` / `.ocrypto` files |
| `encrypt` | `e` | Encrypt file or folder to `.ocrypto` |
| `info` | `i` | View file metadata (no password) |
| `list` | `ls` | List archive contents |
| `verify` | `v` | Verify password correctness |
| `hint` | `h` | Read password hint |

### Global Options

| Option | Short | Description |
|--------|-------|-------------|
| `--verbose` | `-v` | Verbose output (stackable: `-vv`, `-vvv`) |
| `--quiet` | `-q` | Only show errors |
| `--help` | `-h` | Show help |
| `--version` | `-V` | Show version |

### Decrypt Options

| Option | Short | Description |
|--------|-------|-------------|
| `--password` | `-p` | Password |
| `--password-file` | `-P` | Read password from file |
| `--output` | `-o` | Output directory (default: current dir) |
| `--delete` | `-d` | Delete source after success |
| `--overwrite` | `-f` | Overwrite existing files |
| `--skip` | `-s` | Skip existing files |
| `--continue` | `-c` | Continue on errors in batch mode |

### Encrypt Options

| Option | Short | Description |
|--------|-------|-------------|
| `--password` | `-p` | Password |
| `--password-file` | `-P` | Read password from file |
| `--output` | `-o` | Output .ocrypto file path (required) |
| `--algorithm` | `-a` | `aes128` / `aes192` / `aes256` (default: aes128) |
| `--hint` | `-H` | Password hint |
| `--compress` | `-z` | Enable zlib compression |
| `--delete` | `-d` | Delete source after success |

### Password Priority

Passwords are resolved in this order:

1. `-p` command-line argument
2. `-P` password file (first line, trailing newline stripped)
3. `OPEN_CRYPTOR_PASSWORD` environment variable
4. Interactive prompt (if terminal is attached)

---

## Exit Codes

| Code | Meaning |
|------|---------|
| 0 | Success |
| 1 | General error |
| 4 | Invalid file format |
| 5 | IO error |
| 6 | Decryption failed |
| 7 | Partial failure (batch mode) |

---

## GUI Application

OpenCryptor includes a graphical interface built with Tauri.

### Launch

```bash
# Any of these commands opens the GUI
open-cryptor-gui
ocryptg
opg
```

Or use the desktop / Start Menu shortcut (created by MSI installer).

### Features

- **Home screen** with Encrypt / Decrypt options
- **Encrypt page**: Select any file, enter password + optional hint, choose output
- **Decrypt page**: Select .crypto/.ocrypto file, verify password, view archive contents, decrypt
- **Drag & drop** support on the decrypt page
- **Real-time progress bar** with per-chunk updates
- **Output directory** auto-set to input file's parent directory

---

## Next Steps

- [Installation](installation.md) — Download and install
- [Building from Source](building.md) — Compile and develop
