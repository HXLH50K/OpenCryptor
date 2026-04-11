# GPU 加速 AES 解密调研

> **⚠️ 历史文档**: 此调研基于 Phase 1 早期性能数据（21.62 MiB/s）。当前 CPU 实现已达 **800 MiB/s**，GPU 加速不再必要。保留作为技术参考。

## 背景

当前 CPU 解密速度约 21.62 MiB/s，解密 3.68 GB 文件需要约 3 分钟。
用户希望调研 GPU 加速的可行性。

## GPU 加速的挑战

### AES-CBC 模式的限制

**关键问题**: AES-CBC 解密是**可并行**的，但有链式依赖：

- 解密公式: `P[i] = Decrypt(C[i]) XOR C[i-1]`
- 每个块的解密可以并行，但 XOR 需要前一个密文块
- 实际上：**CBC 解密可以完全并行化**！

```
加密: P[i] XOR C[i-1] -> Encrypt -> C[i]  (串行)
解密: C[i] -> Decrypt -> XOR C[i-1] -> P[i]  (并行!)
```

这意味着我们可以：
1. 一次性将所有密文块发送到 GPU
2. 并行解密所有块
3. 然后每个块 XOR 其前一个密文块

### 数据传输开销

- GPU 加速需要将数据传输到 GPU 内存
- 对于大文件，需要分块传输
- 传输带宽可能成为瓶颈（PCIe 带宽约 16 GB/s）

## Rust GPU 框架选项

### 1. wgpu (推荐用于跨平台)

- **优点**: 跨平台（Vulkan/DX12/Metal），Rust 原生
- **缺点**: Compute Shader 需要手写 WGSL
- **适用**: Windows, macOS, Linux

```rust
// 伪代码
let device = wgpu::Device::create(...);
let aes_compute_shader = device.create_shader_module(...);
let buffer = device.create_buffer_from_slice(&ciphertext);
// 执行 compute pass
```

### 2. opencl3

- **优点**: 广泛兼容，成熟稳定
- **缺点**: 需要单独安装 OpenCL 运行时
- **适用**: NVIDIA, AMD, Intel GPU

```rust
use opencl3::*;

let platform = Platform::default()?;
let device = platform.get_devices(CL_DEVICE_TYPE_GPU)?[0];
let context = Context::from_device(&device)?;
let queue = CommandQueue::create(&context, device, 0)?;

// 加载 AES 解密内核
let kernel = Kernel::create(&program, "aes_cbc_decrypt")?;
```

### 3. cudarc (NVIDIA 专用)

- **优点**: 最佳 NVIDIA 性能，直接 CUDA 访问
- **缺点**: 仅限 NVIDIA GPU
- **适用**: NVIDIA GPU

```rust
use cudarc::driver::*;

let dev = CudaDevice::new(0)?;
let ciphertext_dev = dev.htod_copy(ciphertext)?;
// 调用 CUDA kernel
```

### 4. vulkano

- **优点**: 安全的 Vulkan 封装
- **缺点**: API 复杂，学习曲线陡峭
- **适用**: 所有支持 Vulkan 的 GPU

## 性能预期

### 理论加速比

假设：
- CPU 单核 AES-NI: ~5 GB/s
- GPU (RTX 3080): ~100+ GB/s (理论)

实际因素：
- 数据传输开销
- 内核启动开销
- 小块处理效率低

**预期加速**: 2-10x (取决于文件大小和 GPU)

### 何时值得 GPU 加速

| 文件大小 | CPU 时间 | GPU 预期时间 | 值得? |
|---------|---------|-------------|-------|
| 10 MB | 0.5s | 0.2s | ❌ 开销大于收益 |
| 100 MB | 5s | 1s | ⚠️ 边界情况 |
| 1 GB | 50s | 10s | ✅ 明显加速 |
| 10 GB | 500s | 50s | ✅ 非常值得 |

## 推荐方案

### Phase 2 (命令行工具)

**方案 A: CPU 优化优先**

1. 使用 `rayon` 实现多线程解密（利用 CBC 解密可并行的特性）
2. 使用 AES-NI 指令集（`aes` crate 应该自动使用）
3. 优化 I/O（使用 mmap 或更大的缓冲区）

预期加速: 4-8x（取决于 CPU 核心数）

**方案 B: GPU 加速 (可选)**

1. 使用 `wgpu` 实现跨平台 GPU 加速
2. 为 NVIDIA 用户提供 CUDA 后端选项
3. 自动检测 GPU 并选择最佳后端

### 实现优先级

1. **CPU 多线程优化** (2-3 天) - 立即可用，无额外依赖
2. **GPU 加速** (1-2 周) - 仅在 CPU 优化后仍不满足需求时

## 下一步

### CPU 多线程优化 (推荐先做)

```rust
use rayon::prelude::*;

// CBC 解密可以并行化
// 1. 分块读取密文
// 2. 并行解密每个块
// 3. 串行 XOR 前一个密文块

let decrypted: Vec<u8> = encrypted_blocks
    .par_iter()
    .map(|block| aes_decrypt_block(key, block))
    .collect();

// XOR with previous ciphertext blocks
for i in 1..decrypted_blocks.len() {
    xor_block(&mut decrypted_blocks[i], &encrypted_blocks[i-1]);
}
```

### GPU 加速 (后续)

1. 评估 wgpu Compute Shader 的 AES 实现复杂度
2. 考虑使用现有的 GPU AES 库
3. 实现自动 GPU 检测和回退机制

## 结论

1. **Encrypto 原版使用 CPU**，不是 GPU（通过 CommonCrypto）
2. **GPU 加速是可行的**，尤其对于大文件
3. **推荐先做 CPU 多线程优化**，这更简单且普适
4. **GPU 加速作为可选功能**，需要额外 1-2 周开发

---

*调研日期: 2026-01-26*
