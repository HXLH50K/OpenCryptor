# OpenCryptor 开发任务列表

> 基于 [design doc.md](design doc.md) 中的 Roadmap

---

## Phase 1: CLI 原型 ✅ 已完成

**目标**: 验证文件格式解析和解密逻辑

- [x] 实现 Locator 解析（从文件末尾读取）
- [x] 实现 PBKDF2-HMAC-SHA256 密钥派生
- [x] 实现密码验证（RESERVE1 XOR 检查）
- [x] 实现加密目录解密和解析
- [x] 实现单文件解密（含 Zlib 解压缩）
- [x] 用真实 `.crypto` 文件测试解密功能
- [x] 用 3.68 GB 大文件测试解密功能

---

## Phase 2: 完整解密库（命令行工具）✅ 已完成

**目标**: 高性能解密，优化内存和性能

### 已完成 ✅

- [x] **流式解密**: 非压缩文件使用 1MB 缓冲区流式处理
- [x] **进度显示**: 显示解密进度、速度、剩余时间
- [x] **调研 Encrypto 实现**: 
  - Encrypto 使用 **CommonCrypto (CPU)**，不是 GPU
  - 使用流式 CBC 解密 + 小块缓冲区
- [x] **调研 GPU 加速方案**: 见 [docs/gpu-acceleration-research.md](docs/gpu-acceleration-research.md)
- [x] **内存优化验证**: Private Bytes 仅 4.2 MB（Working Set 包含系统缓存，非程序占用）

### 性能现状

| 指标 | 值 |
|------|-----|
| 解密速度 | **631-800 MiB/s** |
| 3.68 GB 文件耗时 | **5-6 秒** |
| 真实内存占用 (Private Bytes) | **~4 MB** ✅ |

### 低优先级优化（暂不实现）

> 当前性能已足够优秀（800 MiB/s），以下优化可在未来需要时实现：

- [ ] ~~CPU 多线程优化 (Rayon)~~ - 当前单线程已达 800 MiB/s
- [ ] ~~GPU 加速~~ - 详见 [docs/gpu-acceleration-research.md](docs/gpu-acceleration-research.md)
- [ ] ~~压缩文件流式解压~~ - 需要 flate2 流式 API，复杂度高

---

## Phase 2.1: CLI 增强 🔄 进行中

> 详细设计文档: [docs/cli-design.md](docs/cli-design.md)

### 设计完成 ✅

- [x] 统一使用 `-i` 参数指定输入文件
- [x] `-o`/`-O`/`--output` 输出目录
- [x] `--delete` / `-d` 解密后删除原文件
- [x] `hint` 子命令（读取密码提示）
- [x] `encrypt` 子命令设计（加密功能）
- [x] `-a`/`--algorithm` 加密算法选项（aes128/aes192/aes256）

### 待实现

- [ ] 重构 CLI 参数结构
- [ ] 实现 `encrypt` 子命令（参考 ENCryptor 实现）
- [ ] 实现 `hint` 子命令
- [ ] 实现 `--delete` 功能
- [ ] 实现交互式密码输入（rpassword）
- [ ] 实现 glob 模式匹配
- [ ] 实现退出码规范

### 子命令列表

| 命令 | 说明 | 状态 |
|------|------|------|
| `decrypt` | 解密文件 | 🔄 增强中 |
| `encrypt` | 加密文件 | 📋 待实现 |
| `hint` | 读取密码提示 | 📋 待实现 |
| `info` | 查看文件信息 | ✅ 已有 |
| `list` | 列出归档内容 | ✅ 已有 |
| `verify` | 验证密码 | ✅ 已有 |

---

## Phase 3: Tauri GUI 🔄 进行中

**目标**: 现代化用户界面

### 已完成 ✅

- [x] 初始化 Tauri + React 项目
- [x] 基本 UI（文件选择、密码输入、输出目录选择）
- [x] 调用 release 版本解密（800 MiB/s 性能）
- [x] 密码验证和文件列表显示

### 待完成

- [ ] **实时进度条** - 当前只显示 0% 和 100%，需要在解密过程中实时更新
  - 需要在 Rust 解密循环中添加回调机制
  - 通过 Tauri 事件发送进度到前端
- [ ] **分别记忆输入文件路径和输出目录路径** - 当前两者使用同一个状态
- [ ] **拖拽区域** - 支持拖放 .crypto 文件
- [ ] **批量解密** - 支持多文件同时解密

### 技术选型

- **前端**: React + TypeScript
- **UI 框架**: 原生 CSS（已实现）
- **后端**: 复用现有 Rust 解密库
- **打包**: Tauri (WiX for Windows)

### 运行命令

```bash
# 开发模式（debug Rust）
cd gui && npm run tauri dev

# 开发模式（release Rust，推荐）
cd gui && npm run tauri dev -- --release

# 构建安装包
cd gui && npm run tauri build
```

---

## Phase 4: 加密功能 (可选)

**目标**: 生成 MacPaw 兼容的加密文件

- [ ] 实现 Session Key 生成
- [ ] 实现 Local Header 写入
- [ ] 实现 Central Directory 写入
- [ ] 实现 Locator 写入
- [ ] 与 MacPaw Encrypto 互操作测试

---

## Phase 5: 发布

- [ ] Windows 安装包 (MSI) - 需要手动下载 WiX 工具
- [ ] 右键菜单集成 "Open with OpenCryptor"
- [ ] 自动更新支持

---

## 工具脚本

| 脚本 | 用途 |
|------|------|
| [`tools/mem_monitor.py`](tools/mem_monitor.py) | 监控进程真实内存占用 (Private Bytes) |
| [`tools/memory_hog.py`](tools/memory_hog.py) | 模拟低内存环境测试 |
| [`tools/copy_test.py`](tools/copy_test.py) | 文件复制基准测试 |

---

## 已知问题 & 技术债务

| 问题 | 状态 | 备注 |
|------|------|------|
| Magic Header 常量顺序 | ✅ 已修复 | 从反转 LE 改为正确 ASCII |
| 密码验证 padding 模式 | ✅ 已修复 | 使用 ccNoPadding (无 padding) |
| 目录解密后数据不完整 | ✅ 已修复 | CBC 链式解密问题 |
| 大文件内存占用过高 | ✅ 已澄清 | 4 MB Private Bytes，Working Set 是系统缓存 |
| GUI 进度条不实时 | ⚠️ 待修复 | 只显示 0% 和 100%，需要添加回调机制 |
| 路径记忆混用 | ⚠️ 待修复 | 输入文件和输出目录应分别记忆 |
| 编译警告 | ⚠️ 低优先级 | 未使用的代码，后续清理 |

---

## 命令参考

```bash
# 编译
cargo build --release

# 显示文件信息 (无需密码)
cargo run --release -- info <file.crypto>

# 验证密码
cargo run --release -- verify <file.crypto> -p <password>

# 列出文件
cargo run --release -- list <file.crypto> -p <password>

# 解密（带进度条）
cargo run --release -- decrypt <file.crypto> -p <password> -o <output_dir>

# 监控内存占用
python tools/mem_monitor.py "target\x86_64-pc-windows-msvc\release\open-cryptor.exe decrypt file.crypto -p password -o ./output"

# GUI 开发
cd gui && npm run tauri dev -- --release
```

---

## 参考资料

- [Encrypto 原版源码](../ENCryptor/) - 流式解密实现参考
- [GPU 加速调研文档](docs/gpu-acceleration-research.md)
- [Tauri 官网](https://tauri.app/)
- [wgpu](https://wgpu.rs/) - Rust GPU 计算框架
- [rayon](https://github.com/rayon-rs/rayon) - 数据并行库

---

*最后更新: 2026-01-26*
