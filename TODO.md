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

## Phase 2: 完整解密库（命令行工具）

**目标**: 高性能解密，参考 Encrypto 原版实现（GPU 解密，内存 < 100MB）

### 性能优化（核心任务）

#### GPU 加速（优先级最高）

参考 Encrypto 原版实现，解密过程使用 GPU (NVIDIA)，几乎不使用 CPU 资源。

- [ ] **调研 Encrypto GPU 实现**: 分析原版如何使用 GPU 进行 AES 解密
  - 检查是否使用 OpenCL / Metal / CUDA
  - 分析内存管理策略（流式 GPU 缓冲区）
- [ ] **选择 GPU 框架**: 
  - 方案 A: `wgpu` (Vulkan/DX12/Metal, 跨平台)
  - 方案 B: `opencl3` (OpenCL, 广泛兼容)
  - 方案 C: `cudarc` (CUDA, NVIDIA 专用但性能最佳)
- [ ] **实现 GPU AES-CBC 解密**:
  - 实现 GPU 端 AES-CBC 内核
  - 实现流式数据传输（避免一次性加载整个文件）
  - 目标: 内存占用 < 100MB

#### CPU 方案（备选）

当 GPU 不可用时的回退方案，需要尽可能榨干 CPU 性能。

- [ ] **SIMD 优化**: 使用 AES-NI 指令集加速
  - 调研 `aes` crate 是否自动使用 AES-NI
  - 如果没有，考虑使用 `aesni` crate 或手写 intrinsics
- [ ] **多线程并行**: 
  - 分块解密 + Rayon 并行处理
  - 流水线设计: 读取 → 解密 → 解压 → 写入 并行
- [ ] **异步 I/O**: 
  - 使用 `tokio` 实现异步文件 I/O
  - 避免 I/O 等待阻塞 CPU

#### 内存优化

不硬性限制内存使用，但避免占用数 GB 内存。可以利用空余内存提高性能。

- [ ] **流式处理**: 分块读取、解密、写入，避免一次性加载整个文件
- [ ] **自适应缓冲区**: 根据可用内存动态调整缓冲区大小
- [ ] **内存映射**: 考虑使用 mmap 减少拷贝

### 功能完善

- [ ] 支持 HMAC 验证（当前跳过）
- [ ] 支持多文件归档
- [ ] 支持目录结构还原（创建子目录）
- [ ] 支持 AES-192 和 AES-256 密钥长度
- [ ] 错误处理优化（更友好的错误消息）
- [ ] 进度显示（解密百分比、速度、剩余时间）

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
| 大文件内存占用过高 | ❌ Phase 2 | 当前将整个文件加载到内存 |
| 解密速度慢 | ❌ Phase 2 | 需要 GPU 加速或 CPU 多线程优化 |
| 14 个编译警告 | ⚠️ 低优先级 | 未使用的代码，后续清理 |

---

## 命令参考

```bash
# 编译
cargo build

# 显示文件信息 (无需密码)
cargo run -- info <file.crypto>

# 验证密码
cargo run -- verify <file.crypto> -p <password>

# 列出文件
cargo run -- list <file.crypto> -p <password>

# 解密
cargo run -- decrypt <file.crypto> -p <password> -o <output_dir>
```

---

## 参考资料

- [Encrypto 原版源码](../ENCryptor/) - GPU 解密实现参考
- [wgpu](https://wgpu.rs/) - Rust GPU 计算框架
- [opencl3](https://crates.io/crates/opencl3) - OpenCL 绑定
- [cudarc](https://crates.io/crates/cudarc) - CUDA 绑定

---

*最后更新: 2026-01-26*
