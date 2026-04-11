# OpenCryptor Development TODO

> Based on [design-doc.md](design-doc.md) roadmap

---

## Phase 1: CLI Prototype ✅ Complete

**Goal**: Validate file format parsing and decryption logic

- [x] Locator parsing (read from file end)
- [x] PBKDF2-HMAC-SHA256 key derivation
- [x] Password verification (RESERVE1 XOR check)
- [x] Encrypted directory decryption and parsing
- [x] Single file decryption (with Zlib decompression)
- [x] Test with real `.crypto` files
- [x] Test with 3.68 GB large file

---

## Phase 2: Full Decryption Library ✅ Complete

**Goal**: High-performance decryption with memory/perf optimization

- [x] **Streaming decryption**: 1MB buffer for uncompressed files
- [x] **Progress display**: Speed, ETA, progress bar
- [x] **Memory optimization**: ~4 MB private bytes for 3.68 GB file
- [x] **Performance**: 631-800 MiB/s, 5-6s for 3.68 GB

### Deferred Optimizations (not needed)

- [ ] ~~CPU multithreading (Rayon)~~ — single-thread achieves 800 MiB/s
- [ ] ~~GPU acceleration~~ — see [gpu-acceleration-research.md](gpu-acceleration-research.md)
- [ ] ~~Streaming decompression for compressed files~~ — complex, low priority

---

## Phase 3: CLI Enhancement ✅ Complete

> Design doc: [cli-design.md](cli-design.md)

### Commands

| Command | Alias | Status |
|---------|-------|--------|
| `decrypt` | `d` | ✅ Glob, batch, --delete, --overwrite, --skip, --continue |
| `encrypt` | `e` | ✅ AES-128/192/256, compression, hint |
| `info` | `i` | ✅ No password needed |
| `list` | `ls` | ✅ Shows archive contents |
| `verify` | `v` | ✅ Password check |
| `hint` | `h` | ✅ Extract password hint |
| _(no subcommand)_ | — | ✅ Smart detect: `-p` → decrypt, no `-p` → info |

### CLI Features

- [x] Positional input (no mandatory `-i`)
- [x] Subcommand short aliases (`d`, `e`, `i`, `ls`, `v`, `h`)
- [x] Smart mode (auto-detect decrypt/info from args)
- [x] All high-frequency params with short+long forms
- [x] Interactive password input (rpassword)
- [x] Glob pattern matching
- [x] Exit codes
- [x] `--delete` / `--overwrite` / `--skip` / `--continue`
- [x] Installer aliases: `ocrypt`, `op` (via .cmd wrappers)
- [ ] `-P/--password-file` — designed but not yet implemented

---

## Phase 4: GUI Application 🔄 In Progress

**Goal**: Modern desktop UI wrapping the CLI library

**Stack**: Tauri + React + TypeScript

### Implemented ✅

- [x] Tauri + React project initialized
- [x] File selection dialog (.crypto/.ocrypto filter)
- [x] File info display (no password needed)
- [x] Password input and verification
- [x] File listing with sizes
- [x] Decryption (async background thread, release perf)
- [x] Basic progress events (start/done)

### TODO

- [ ] **Real-time progress bar** — currently only 0% and 100%
  - Add callback mechanism in Rust decrypt loop
  - Send progress via Tauri events to frontend
- [ ] **Drag & drop** — drop .crypto files onto the window
- [ ] **Batch decryption** — multiple files in one session
- [ ] **Separate input/output path memory** — currently shared state
- [ ] **Encryption UI** — file/folder selection, algorithm picker, hint input
- [ ] **Settings** — default output directory, theme, language
- [ ] **Error handling UX** — user-friendly error messages and recovery

### Dev Commands

```bash
# Development (release Rust, recommended)
cd gui && npm run tauri dev -- --release

# Build installer
cd gui && npm run tauri build
```

---

## Phase 5: Packaging & Release 🔄 In Progress

**Goal**: Single combined installer with optional GUI

### Installer Design

- **Combined MSI installer**: CLI is mandatory, GUI is optional (default: install both)
- Power users / headless servers can deselect GUI during setup
- Installer creates `ocrypt.cmd` and `op.cmd` aliases in PATH

### TODO

- [x] PowerShell install/uninstall scripts (CLI)
- [x] WiX manifest (wix/main.wxs)
- [x] Build-release script (installer/build-release.ps1)
- [ ] **Combined MSI installer** — single package with CLI (required) + GUI (optional component)
- [ ] **Windows context menu** — "Decrypt with OpenCryptor" right-click on .crypto files
- [ ] **Auto-update** — check for updates on launch
- [ ] **macOS / Linux packages** — .dmg, .deb, .AppImage (future)

---

## Performance Reference

| Metric | Value |
|--------|-------|
| Decrypt speed | **631-800 MiB/s** |
| 3.68 GB file | **5-6 seconds** |
| Memory (Private Bytes) | **~4 MB** |

---

## Known Issues & Tech Debt

| Issue | Status | Notes |
|-------|--------|-------|
| GUI progress bar not real-time | ⚠️ Fix in Phase 4 | Only shows 0% and 100% |
| Input/output path memory shared | ⚠️ Fix in Phase 4 | Should be separate state |
| `-P/--password-file` not implemented | ⏳ Low priority | Flag exists, logic pending |
| Compilation warnings | ⚠️ Low priority | Unused code, clean up later |
| Minimal test coverage | ⚠️ Medium priority | Only 2 test modules exist |

---

## Dev Commands

```bash
# Build CLI
cargo build --release

# Run CLI
open-cryptor info file.crypto
open-cryptor d file.crypto -p password -o ./output

# Memory monitoring
python tools/mem_monitor.py "target/x86_64-pc-windows-msvc/release/open-cryptor.exe decrypt file.crypto -p password -o ./output"

# GUI development (release Rust, recommended)
cd gui && npm run tauri dev -- --release

# Build GUI installer
cd gui && npm run tauri build
```

---

## Utility Scripts

| Script | Purpose |
|--------|---------|
| `tools/mem_monitor.py` | Monitor real memory usage (Private Bytes) |
| `tools/memory_hog.py` | Simulate low-memory environment |
| `tools/copy_test.py` | File copy benchmark |
| `tools/analyze-crypto.ps1` | Analyze .crypto file structure |

*latest update: 2026-04-11*
