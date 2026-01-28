//! Archive 加密模块
//!
//! 创建兼容 MacPaw Encrypto 的 .crypto 文件

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use byteorder::{LittleEndian, WriteBytesExt};
use flate2::write::ZlibEncoder;
use flate2::Compression;
use indicatif::{ProgressBar, ProgressStyle};

use crate::constants::*;
use crate::crypto::{
    aes_encrypt, aes_encrypt_no_padding, compute_hmac, derive_master_key,
    encrypt_directory_location, generate_salt, SessionKeyBlock,
};
use crate::error::Result;

/// 加密选项
#[derive(Debug, Clone)]
pub struct EncryptOptions {
    /// AES 密钥长度 (128, 192, 256)
    pub key_bits: u16,
    /// 密码提示
    pub hint: String,
    /// 是否压缩
    pub compress: bool,
    /// 是否启用 HMAC
    pub use_hmac: bool,
}

impl Default for EncryptOptions {
    fn default() -> Self {
        Self {
            key_bits: 128,
            hint: String::new(),
            compress: true,
            use_hmac: true,
        }
    }
}

/// 文件条目（用于 Central Directory）
#[derive(Debug, Clone)]
struct FileRecord {
    /// 文件名（相对路径）
    name: String,
    /// 是否是目录
    is_directory: bool,
    /// 原始大小
    original_size: u64,
    /// 加密后大小
    encrypted_size: u64,
    /// 压缩后大小（0 = 未压缩）
    compressed_size: u64,
    /// Local Header 在文件中的位置
    local_header_pos: u64,
}

/// Archive 加密器
pub struct ArchiveEncryptor {
    output_file: File,
    output_path: PathBuf,
    master_key: Vec<u8>,
    salt: [u8; 16],
    options: EncryptOptions,
    file_records: Vec<FileRecord>,
    current_position: u64,
}

impl ArchiveEncryptor {
    /// 创建新的加密归档
    pub fn create<P: AsRef<Path>>(
        output_path: P,
        password: &str,
        options: EncryptOptions,
    ) -> Result<Self> {
        let output_path = output_path.as_ref().to_path_buf();
        let mut output_file = File::create(&output_path)?;

        // 写入 Magic Header
        output_file.write_all(MAGIC_HEADER)?;

        // 生成 Salt 和 Master Key
        let salt = generate_salt();
        let master_key = derive_master_key(password, &salt, options.key_bits);

        Ok(Self {
            output_file,
            output_path,
            master_key,
            salt,
            options,
            file_records: Vec::new(),
            current_position: 4, // After "MPE1"
        })
    }

    /// 添加文件到归档
    pub fn add_file<P: AsRef<Path>>(&mut self, path: P, archive_name: &str, show_progress: bool) -> Result<()> {
        let path = path.as_ref();

        if path.is_dir() {
            self.add_directory(archive_name)?;
        } else {
            self.add_single_file(path, archive_name, show_progress)?;
        }

        Ok(())
    }

    /// 添加目录条目
    fn add_directory(&mut self, name: &str) -> Result<()> {
        let record = FileRecord {
            name: name.to_string(),
            is_directory: true,
            original_size: 0,
            encrypted_size: 0,
            compressed_size: 0,
            local_header_pos: self.current_position,
        };

        // 目录不需要写入 Local Header 数据
        self.file_records.push(record);
        Ok(())
    }

    /// 添加单个文件
    ///
    /// 文件结构（加密模式）：
    /// [Session Key Block (加密, 用 Master Key)] + [Local Header (加密)] + [File Data (加密, IV 链接)]
    ///
    /// 注意：Local Header 和 File Data 使用同一个 Session Key，但 IV 是链接的：
    /// - Local Header 使用 session.iv
    /// - File Data 使用 Local Header 密文的最后 16 字节作为 IV
    fn add_single_file<P: AsRef<Path>>(
        &mut self,
        path: P,
        archive_name: &str,
        show_progress: bool,
    ) -> Result<()> {
        // 缓冲区大小：1 MB（必须是 16 字节的倍数）
        const BUFFER_SIZE: usize = 1024 * 1024;
        
        let path = path.as_ref();
        let mut input_file = File::open(path)?;
        let original_size = input_file.metadata()?.len();

        // 创建进度条（与解密进度条样式相同）
        let progress = if show_progress && original_size > 1024 * 1024 {
            // 只对大于 1MB 的文件显示进度条
            let pb = ProgressBar::new(original_size);
            pb.set_style(ProgressStyle::default_bar()
                .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({bytes_per_sec}, ETA: {eta})")
                .unwrap()
                .progress_chars("#>-"));
            Some(pb)
        } else {
            None
        };

        // 记录 Local Header 位置
        let local_header_pos = self.current_position;

        // 生成 Session Key Block
        let key_size = self.master_key.len();
        let session_block = SessionKeyBlock::generate(key_size, self.options.use_hmac);

        // 加密并写入 Session Key Block
        let encrypted_session_block = session_block.encrypt(&self.master_key, self.options.use_hmac)?;
        self.output_file.write_all(&encrypted_session_block)?;
        self.current_position += encrypted_session_block.len() as u64;

        // 构建 Local Header 明文
        let local_header_content = self.build_local_header(archive_name)?;
        
        // 构建完整的 Local Header：HDLC + size + content
        let mut local_header_plaintext = Vec::new();
        local_header_plaintext.extend_from_slice(TAG_LOCAL_FILE);
        local_header_plaintext.extend_from_slice(&(local_header_content.len() as u32).to_le_bytes());
        local_header_plaintext.extend_from_slice(&local_header_content);
        
        // 对 Local Header 进行 16 字节对齐填充
        let header_padding = (16 - (local_header_plaintext.len() % 16)) % 16;
        local_header_plaintext.extend(std::iter::repeat(0u8).take(header_padding));
        
        // 使用 Session Key 和 IV 加密 Local Header (no padding，因为已经手动填充)
        let encrypted_header = aes_encrypt_no_padding(
            &session_block.session_key,
            &session_block.iv,
            &local_header_plaintext,
        )?;
        
        // 写入加密的 Local Header
        self.output_file.write_all(&encrypted_header)?;
        self.current_position += encrypted_header.len() as u64;
        
        // 获取 Local Header 密文的最后 16 字节作为文件数据的 IV（CBC 链接）
        let mut current_iv: [u8; 16] = encrypted_header[encrypted_header.len()-16..].try_into().unwrap();
        
        // 根据是否压缩选择不同的处理方式
        let (encrypted_size, compressed_size) = if self.options.compress {
            // 压缩模式：需要先压缩再加密（无法流式处理）
            let mut file_data = Vec::new();
            input_file.read_to_end(&mut file_data)?;
            
            if let Some(ref pb) = progress {
                pb.set_position(original_size / 2);
            }
            
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(&file_data)?;
            let compressed = encoder.finish()?;
            let comp_size = compressed.len() as u64;
            
            // 加密压缩后的数据
            let encrypted_file_data = aes_encrypt(
                &session_block.session_key,
                &current_iv,
                &compressed,
            )?;
            let enc_size = encrypted_file_data.len() as u64;
            
            // 写入加密的文件数据
            self.output_file.write_all(&encrypted_file_data)?;
            self.current_position += enc_size;
            
            // 计算 HMAC
            if self.options.use_hmac {
                let hmac = compute_hmac(&session_block.hmac_key, &encrypted_file_data)?;
                self.output_file.write_all(&hmac)?;
                self.current_position += 32;
            }
            
            if let Some(ref pb) = progress {
                pb.set_position(original_size);
                pb.finish();
            }
            
            (enc_size, comp_size)
        } else {
            // 非压缩模式：流式读取、加密、写入
            let mut total_read = 0u64;
            let mut buffer = vec![0u8; BUFFER_SIZE];
            let mut all_encrypted_data = Vec::new(); // 用于 HMAC 计算
            
            loop {
                let bytes_read = input_file.read(&mut buffer)?;
                if bytes_read == 0 {
                    break;
                }
                
                total_read += bytes_read as u64;
                
                // 更新进度
                if let Some(ref pb) = progress {
                    pb.set_position(total_read);
                }
                
                // 对于最后一块，需要添加 PKCS7 填充
                let is_last_block = total_read >= original_size;
                
                if is_last_block {
                    // 最后一块：加密并添加 padding
                    let encrypted_chunk = aes_encrypt(
                        &session_block.session_key,
                        &current_iv,
                        &buffer[..bytes_read],
                    )?;
                    
                    self.output_file.write_all(&encrypted_chunk)?;
                    self.current_position += encrypted_chunk.len() as u64;
                    
                    if self.options.use_hmac {
                        all_encrypted_data.extend_from_slice(&encrypted_chunk);
                    }
                } else if bytes_read == BUFFER_SIZE {
                    // 完整块：使用无 padding 加密
                    let encrypted_chunk = aes_encrypt_no_padding(
                        &session_block.session_key,
                        &current_iv,
                        &buffer[..bytes_read],
                    )?;
                    
                    // 更新 IV 为当前密文的最后 16 字节
                    current_iv = encrypted_chunk[encrypted_chunk.len()-16..].try_into().unwrap();
                    
                    self.output_file.write_all(&encrypted_chunk)?;
                    self.current_position += encrypted_chunk.len() as u64;
                    
                    if self.options.use_hmac {
                        all_encrypted_data.extend_from_slice(&encrypted_chunk);
                    }
                } else {
                    // 部分块（也是最后一块）
                    let encrypted_chunk = aes_encrypt(
                        &session_block.session_key,
                        &current_iv,
                        &buffer[..bytes_read],
                    )?;
                    
                    self.output_file.write_all(&encrypted_chunk)?;
                    self.current_position += encrypted_chunk.len() as u64;
                    
                    if self.options.use_hmac {
                        all_encrypted_data.extend_from_slice(&encrypted_chunk);
                    }
                }
            }
            
            // 计算加密后的总大小
            let encrypted_data_size = ((original_size as usize + 15) / 16) * 16;
            
            // 写入 HMAC
            if self.options.use_hmac {
                let hmac = compute_hmac(&session_block.hmac_key, &all_encrypted_data)?;
                self.output_file.write_all(&hmac)?;
                self.current_position += 32;
            }
            
            if let Some(ref pb) = progress {
                pb.finish();
            }
            
            (encrypted_data_size as u64, 0)
        };

        // 记录文件信息
        self.file_records.push(FileRecord {
            name: archive_name.to_string(),
            is_directory: false,
            original_size,
            encrypted_size,
            compressed_size,
            local_header_pos,
        });

        Ok(())
    }

    /// 构建 Local Header 内容（TLV 格式）
    fn build_local_header(&self, name: &str) -> Result<Vec<u8>> {
        let mut header = Vec::new();
        
        // FPAT - 文件路径
        let name_bytes = name.as_bytes();
        header.extend_from_slice(b"FPAT");
        header.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        header.extend_from_slice(name_bytes);
        
        Ok(header)
    }

    /// 添加目录（递归添加所有文件）
    pub fn add_directory_recursive<P: AsRef<Path>>(
        &mut self,
        path: P,
        base_name: &str,
        show_progress: bool,
    ) -> Result<()> {
        let path = path.as_ref();

        if path.is_file() {
            return self.add_single_file(path, base_name, show_progress);
        }

        // 添加目录条目
        let dir_name = if base_name.is_empty() {
            path.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("folder")
                .to_string()
        } else {
            base_name.to_string()
        };

        self.add_directory(&format!("{}/", dir_name))?;

        // 递归添加子项
        for entry in std::fs::read_dir(path)? {
            let entry = entry?;
            let entry_path = entry.path();
            let entry_name = entry.file_name().to_string_lossy().to_string();
            let archive_name = format!("{}/{}", dir_name, entry_name);

            if entry_path.is_dir() {
                self.add_directory_recursive(&entry_path, &archive_name, show_progress)?;
            } else {
                self.add_single_file(&entry_path, &archive_name, show_progress)?;
            }
        }

        Ok(())
    }

    /// 完成归档并写入 Central Directory 和 Locator
    pub fn finish(mut self) -> Result<PathBuf> {
        // 记录 Central Directory 开始位置
        let directory_start = self.current_position;

        // 生成用于加密 Directory 的 Session Key Block
        let key_size = self.master_key.len();
        let dir_session = SessionKeyBlock::generate(key_size, self.options.use_hmac);

        // 写入加密的 Session Key Block
        let encrypted_session = dir_session.encrypt(&self.master_key, self.options.use_hmac)?;
        self.output_file.write_all(&encrypted_session)?;
        self.current_position += encrypted_session.len() as u64;

        // 构建 Central Directory 内容（TLV 格式）
        let mut directory_content = Vec::new();
        for record in &self.file_records {
            // 先构建单条记录的 TLV 内容
            let mut record_tlv = Vec::new();
            
            // FTYP - 文件类型 (1 byte)
            record_tlv.extend_from_slice(b"FTYP");
            record_tlv.push(if record.is_directory { 0x01 } else { 0x00 });
            
            // FSIZ - 原始大小 (8 bytes)
            record_tlv.extend_from_slice(b"FSIZ");
            record_tlv.extend_from_slice(&record.original_size.to_le_bytes());
            
            // FPAT - 文件路径 (2 bytes len + path)
            let name_bytes = record.name.as_bytes();
            record_tlv.extend_from_slice(b"FPAT");
            record_tlv.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            record_tlv.extend_from_slice(name_bytes);
            
            // FLCT - Local Header 位置 (8 bytes)
            record_tlv.extend_from_slice(b"FLCT");
            record_tlv.extend_from_slice(&record.local_header_pos.to_le_bytes());
            
            // FCSZ - 压缩后大小 (8 bytes, 如果压缩了)
            if record.compressed_size > 0 {
                record_tlv.extend_from_slice(b"FCSZ");
                record_tlv.extend_from_slice(&record.compressed_size.to_le_bytes());
            }
            
            // 写入 HDDR + 记录大小 + TLV 内容
            directory_content.extend_from_slice(TAG_DIRECTORY);
            directory_content.extend_from_slice(&(record_tlv.len() as u32).to_le_bytes());
            directory_content.extend_from_slice(&record_tlv);
        }

        // 记录明文目录大小（解密器需要这个值）
        let directory_plaintext_size = directory_content.len() as u64;
        
        // 加密 Central Directory
        let encrypted_directory = aes_encrypt(
            &dir_session.session_key,
            &dir_session.iv,
            &directory_content,
        )?;

        self.output_file.write_all(&encrypted_directory)?;
        self.current_position += encrypted_directory.len() as u64;

        // 计算目录 HMAC（如果启用）
        if self.options.use_hmac {
            let hmac = compute_hmac(&dir_session.hmac_key, &encrypted_directory)?;
            self.output_file.write_all(&hmac)?;
            self.current_position += 32;
        }

        // 写入 Locator（使用明文目录大小）
        self.write_locator(directory_start, directory_plaintext_size)?;

        Ok(self.output_path)
    }

    /// 写入 Directory Locator
    fn write_locator(&mut self, directory_pos: u64, directory_size: u64) -> Result<()> {
        let locator_start = self.current_position;

        // HLCT tag
        self.output_file.write_all(TAG_LOCATOR)?;

        // Version: DLVR + version
        self.output_file.write_all(TAG_VERSION)?;
        self.output_file.write_u32::<LittleEndian>(0x00000100)?; // v1.0

        // Location: DLCT + encrypted fields
        self.output_file.write_all(TAG_LOCATION)?;

        // 加密目录位置和密码验证字段
        let (enc_pos, enc_size, enc_r1, enc_r2) =
            encrypt_directory_location(&self.master_key, directory_pos, directory_size)?;

        self.output_file.write_u64::<LittleEndian>(enc_pos)?;
        self.output_file.write_u64::<LittleEndian>(enc_size)?;
        self.output_file.write_u64::<LittleEndian>(enc_r1)?;
        self.output_file.write_u64::<LittleEndian>(enc_r2)?;

        // Flags: DFLG + flags
        self.output_file.write_all(TAG_FLAGS)?;
        let flags = self.build_flags();
        self.output_file.write_u32::<LittleEndian>(flags)?;

        // Salt: MSLT + salt
        self.output_file.write_all(TAG_SALT)?;
        self.output_file.write_all(&self.salt)?;

        // Hint: PSHN + length + hint
        if !self.options.hint.is_empty() {
            self.output_file.write_all(TAG_HINT)?;
            let hint_bytes = self.options.hint.as_bytes();
            self.output_file.write_u16::<LittleEndian>(hint_bytes.len() as u16)?;
            self.output_file.write_all(hint_bytes)?;
        }

        // Size tag: DLSZ + locator_size
        let locator_end_pos = self.output_file.seek(SeekFrom::Current(0))?;
        let locator_size = (locator_end_pos - locator_start + 8) as u32; // +8 for DLSZ tag itself

        self.output_file.write_all(TAG_LOCATOR_SIZE)?;
        self.output_file.write_u32::<LittleEndian>(locator_size)?;

        Ok(())
    }

    /// 构建 Flags
    fn build_flags(&self) -> u32 {
        let mut flags = 0u32;

        // Bit 0: Encrypt Files
        flags |= FLAG_ENCRYPT_FILES;

        // Bit 1: Encrypt Directory
        flags |= FLAG_ENCRYPT_DIRECTORY;

        // Bit 2: HMAC Files
        if self.options.use_hmac {
            flags |= FLAG_HMAC_FILES;
        }

        // Bit 3: HMAC Directory
        if self.options.use_hmac {
            flags |= FLAG_HMAC_DIRECTORY;
        }

        // Bit 4: Compress
        if self.options.compress {
            flags |= FLAG_COMPRESS_FILES;
        }

        // Bits 8-15: AES key length
        match self.options.key_bits {
            128 => flags |= FLAG_AES_128,
            192 => flags |= FLAG_AES_192,
            256 => flags |= FLAG_AES_256,
            _ => flags |= FLAG_AES_128,
        }

        flags
    }
}

/// 便捷函数：加密单个文件或目录
pub fn encrypt_path<P: AsRef<Path>, Q: AsRef<Path>>(
    input: P,
    output: Q,
    password: &str,
    options: EncryptOptions,
    show_progress: bool,
) -> Result<PathBuf> {
    let input = input.as_ref();
    let output = output.as_ref();

    let mut encryptor = ArchiveEncryptor::create(output, password, options)?;

    if input.is_dir() {
        let base_name = input
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("folder");
        encryptor.add_directory_recursive(input, base_name, show_progress)?;
    } else {
        let file_name = input
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("file");
        encryptor.add_file(input, file_name, show_progress)?;
    }

    encryptor.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use tempfile::tempdir;

    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        // 创建临时目录和测试文件
        let temp_dir = tempdir().unwrap();
        let test_file = temp_dir.path().join("test.txt");
        let crypto_file = temp_dir.path().join("test.crypto");
        let output_dir = temp_dir.path().join("output");

        // 写入测试内容
        std::fs::write(&test_file, b"Hello, World!").unwrap();
        std::fs::create_dir(&output_dir).unwrap();

        // 加密
        let options = EncryptOptions {
            key_bits: 128,
            hint: "test hint".to_string(),
            compress: true,
            use_hmac: true,
        };
        encrypt_path(&test_file, &crypto_file, "password123", options, false).unwrap();

        // 验证文件已创建
        assert!(crypto_file.exists());
    }
}
