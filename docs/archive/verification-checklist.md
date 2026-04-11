# OpenCryptor 验证清单 (Verification Checklist)

> 在开始编码前，请完成以下验证步骤以确认文件格式规范正确。

---

## 1. Magic Bytes 验证

### 1.1 文件头验证

- [ ] 用 Hex Editor 打开一个真实的 `.crypto` 文件
- [ ] 确认文件开头 4 字节为: `31 45 50 4D` (ASCII: "1EPM", 即 "MPE1" little-endian)

**实际观察到的值**: `4d 50 45 31`

### 1.2 文件尾验证

- [ ] 跳转到文件末尾
- [ ] 确认最后 8 字节格式为: `5A 53 4C 44 XX XX XX XX` (ASCII: "ZSLD" + 4字节大小)
  - `5A 53 4C 44` = "DLSZ" tag (little-endian)
  - `XX XX XX XX` = Locator 总大小 (u32, little-endian)

**实际观察到的值**: `44 4c 53 5a 15 2b 00 00` / `44 4c 53 5a 3f 2b 00 00` / `44 4c 53 5a 3f 2b 00 00`

**Locator 大小 (解析后)**: `____` bytes 

---

## 2. Directory Locator 验证

根据文件尾读取的 Locator 大小，向前偏移读取 Locator 内容。

### 2.1 Locator Header

- [ ] 确认 Locator 开头 4 字节为: `54 43 4C 48` (ASCII: "HLCT")

**实际观察到的值**: `__ __ __ __`

### 2.2 Master Salt

- [ ] 找到 Salt tag: `54 4C 53 4D` (ASCII: "MSLT")
- [ ] 确认其后有 16 字节的 Salt 数据

**Salt (hex)**: `__ __ __ __ __ __ __ __ __ __ __ __ __ __ __ __`

### 2.3 Password Hint

- [ ] 找到 Hint tag: `4E 48 53 50` (ASCII: "PSHN")
- [ ] 读取 2 字节长度 + UTF-8 字符串

**Hint 长度**: `____` bytes  
**Hint 内容**: `________________`

### 2.4 Flags

- [ ] 找到 Flags tag: `47 4C 46 44` (ASCII: "DFLG")
- [ ] 读取 4 字节 flags

**Flags (hex)**: `__ __ __ __`

**解析 Flags**:
- [ ] Bit 0 (Encrypt Files): ____
- [ ] Bit 1 (Encrypt Directory): ____
- [ ] Bit 2 (HMAC Files): ____
- [ ] Bit 3 (HMAC Directory): ____
- [ ] Bit 4 (Compress Files): ____
- [ ] Bits 8-15 (AES Key Size): ____ (01=128, 02=192, 03=256)

---

## 3. PBKDF2 参数验证

使用已知密码的测试文件进行验证。

### 3.1 测试文件信息

**文件名**: `________________`  
**已知密码**: `________________`  
**Salt (从上面提取)**: `________________`

### 3.2 密钥派生测试

- [ ] 使用 PBKDF2-HMAC-SHA256
- [ ] 迭代次数: 4096
- [ ] 输出长度: 根据 Flags 确定 (16/24/32 bytes)

**派生的 Master Key (hex)**: `________________`

### 3.3 密码验证测试

- [ ] 解密 Locator 中的 reserved1 和 reserved2 (各 8 字节)
- [ ] 计算 `reserved1 XOR reserved2`
- [ ] 确认结果等于 `0x3145565245534552` ("RESERVE1")

**reserved1 (解密后, hex)**: `________________`  
**reserved2 (解密后, hex)**: `________________`  
**XOR 结果**: `________________`  
**验证通过**: [ ] 是 / [ ] 否

---

## 4. 文件内容结构验证

### 4.1 Local File Entry

- [ ] 在 Magic Header (4 bytes) 之后，找到第一个文件条目
- [ ] 确认 Session Key Block 存在 (32-64 bytes，取决于配置)
- [ ] 确认 Local Header tag: `43 4C 44 48` (ASCII: "HDLC")

### 4.2 Central Directory

- [ ] 根据 Locator 中的 directoryPosition 定位
- [ ] 解密后确认包含 `52 44 44 48` (ASCII: "HDDR") 记录

---

## 5. 完整解密测试

- [ ] 成功解密测试文件
- [ ] 解密后的文件与原始文件一致 (可用 MD5/SHA256 校验)

**原始文件 Hash**: `________________`  
**解密后文件 Hash**: `________________`  
**一致性验证**: [ ] 通过 / [ ] 失败

---

## 6. 备注

记录验证过程中发现的任何异常或与文档不符之处：

```
(在此记录)


```

---

## 验证完成确认

- [ ] 所有关键检查点已通过
- [ ] 文件格式规范与实际文件一致
- [ ] 可以开始 Phase 1 开发

**验证人**: ________________  
**日期**: ________________
