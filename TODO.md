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

## Phase 2: 完整解密库（命令行工具）🔄 进行中

**目标**: 高性能解密，优化内存和性能

### 已完成 ✅

- [x] **流式解密**: 非压缩文件使用 1MB 缓冲区流式处理
- [x] **进度显示**: 显示解密进度、速度、剩余时间
- [x] **调研 Encrypto 实现**: 
  - Encrypto 使用 **CommonCrypto (CPU)**，不是 GPU
  - 使用流式 CBC 解密 + 小块缓冲区
- [x] **调研 GPU 加速方案**: 见 [docs/gpu-acceleration-research.md](docs/gpu-acceleration-research.md)

### 性能现状

| 指标 | 值 |
|------|-----|
| 解密速度 | 21.62 MiB/s |
| 3.68 GB 文件耗时 | 2分54秒 |
| 内存占用 | 低（非压缩文件流式处理）|

### 待完成

#### CPU 多线程优化（推荐优先）

AES-CBC 解密可以并行化（每个块独立解密，然后 XOR 前一个密文块）。

- [ ] **Rayon 多线程解密**: 分块读取 → 并行解密 → XOR → 流式写入
- [ ] **验证 AES-NI**: 确认 `aes` crate 自动使用 AES-NI 指令集
- [ ] **优化缓冲区大小**: 测试不同缓冲区大小的性能影响

预期加速: 4-8x（取决于 CPU 核心数）

#### GPU 加速（可选，后续）

详见 [docs/gpu-acceleration-research.md](docs/gpu-acceleration-research.md)

- [ ] **wgpu Compute Shader**: 跨平台 GPU 加速
- [ ] **CUDA 后端**: NVIDIA GPU 专用高性能方案
- [ ] **自动检测**: GPU 可用时自动使用，否则回退 CPU

预期加速: 2-10x（取决于 GPU 和文件大小）

#### 功能完善

- [ ] 支持 HMAC 验证（当前跳过）
- [ ] 支持多文件归档
- [ ] 支持目录结构还原（创建子目录）
- [ ] 支持 AES-192 和 AES-256 密钥长度
- [ ] 错误处理优化（更友好的错误消息）

---

## Phase 3: Tauri GUI

**目标**: 现代化用户界面

- [ ] 初始化 Tauri + React 项目
- [ ] 实现拖拽区域
- [ ] 实现密码输入（支持粘贴）
- [ ] 实现路径记忆
- [ ] 实现批量解密 + 进度显示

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

- [ ] Windows 安装包 (MSI/NSIS)
- [ ] 右键菜单集成 "Open with OpenCryptor"
- [ ] 自动更新支持

---

## 已知问题 & 技术债务

| 问题 | 状态 | 备注 |
|------|------|------|
| Magic Header 常量顺序 | ✅ 已修复 | 从反转 LE 改为正确 ASCII |
| 密码验证 padding 模式 | ✅ 已修复 | 使用 ccNoPadding (无 padding) |
| 目录解密后数据不完整 | ✅ 已修复 | CBC 链式解密问题 |
| 大文件内存占用过高 | ✅ 已修复 | 流式处理（非压缩文件）|
| 压缩文件内存占用 | ⚠️ 待优化 | 需要先收集再解压 |
| 解密速度 | ⚠️ 待优化 | 21 MiB/s，可通过多线程提升 |
| 15 个编译警告 | ⚠️ 低优先级 | 未使用的代码，后续清理 |

---

## 命令参考

```bash
# 编译
cargo build

# 编译发布版（更快）
cargo build --release

# 显示文件信息 (无需密码)
cargo run -- info <file.crypto>

# 验证密码
cargo run -- verify <file.crypto> -p <password>

# 列出文件
cargo run -- list <file.crypto> -p <password>

# 解密（带进度条）
cargo run -- decrypt <file.crypto> -p <password> -o <output_dir>
```

---

## 参考资料

- [Encrypto 原版源码](../ENCryptor/) - 流式解密实现参考
- [GPU 加速调研文档](docs/gpu-acceleration-research.md)
- [wgpu](https://wgpu.rs/) - Rust GPU 计算框架
- [rayon](https://github.com/rayon-rs/rayon) - 数据并行库

---

*最后更新: 2026-01-26*
