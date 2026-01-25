# OpenCryptor 开发任务列表

> 基于 [design doc.md](design doc.md) 中的 Roadmap

---

## Phase 1: CLI 原型 ✅ (部分完成)

**目标**: 验证文件格式解析和解密逻辑

- [x] 实现 Locator 解析（从文件末尾读取）
- [x] 实现 PBKDF2-HMAC-SHA256 密钥派生
- [x] 实现密码验证（RESERVE1 XOR 检查）
- [ ] 实现单文件解密（不含压缩/HMAC）
- [ ] 用真实 `.crypto` 文件测试解密功能

### 当前阻塞问题

- [ ] **修复目录解析**: 解密后的目录数据大小 (144 bytes) 小于记录声称的大小 (184 bytes)
  - 可能原因 1: 目录数据使用了压缩
  - 可能原因 2: `directory_size` 的含义需要重新理解

---

## Phase 2: 完整解密库

**目标**: 处理所有边界情况

- [ ] 支持 zlib 解压缩（目录和文件数据）
- [ ] 支持 HMAC 验证
- [ ] 支持多文件归档
- [ ] 流式处理大文件（内存 <10MB）
- [ ] Rayon 批量并行解密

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
| 目录解密后数据不完整 | ❌ 待修复 | 需要调查压缩或格式问题 |
| 17 个编译警告 | ⚠️ 低优先级 | 未使用的代码，后续清理 |

---

## 命令参考

```bash
# 编译
cargo build

# 显示文件信息 (无需密码)
cargo run -- info <file.crypto>

# 验证密码
cargo run -- verify <file.crypto> -p <password>

# 列出文件 (WIP)
cargo run -- list <file.crypto> -p <password>

# 解密 (WIP)
cargo run -- extract <file.crypto> -p <password> -o <output_dir>
```

---

*最后更新: 2026-01-25*
