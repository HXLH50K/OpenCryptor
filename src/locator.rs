//! Directory Locator 解析模块
//! 
//! Locator 位于 .crypto 文件末尾，包含:
//! - Salt (用于密钥派生)
//! - Password Hint
//! - Flags (加密选项)
//! - Directory 位置和大小

use std::io::{Read, Seek, SeekFrom};
use byteorder::{LittleEndian, ReadBytesExt};

use crate::constants::*;
use crate::error::{CryptoError, Result};

/// Directory Locator 结构
#[derive(Debug, Clone)]
pub struct Locator {
    /// 版本号 (通常为 0x00000100 = v1.0)
    pub version: u32,
    /// Central Directory 在文件中的偏移位置
    pub directory_position: u64,
    /// Central Directory 的大小
    pub directory_size: u64,
    /// 密码验证字段1 (加密后)
    pub reserved1: u64,
    /// 密码验证字段2 (加密后)
    pub reserved2: u64,
    /// 功能标志
    pub flags: u32,
    /// Master Salt (16 bytes)
    pub salt: [u8; 16],
    /// 密码提示
    pub hint: String,
}

impl Locator {
    /// 从文件读取 Locator
    pub fn from_reader<R: Read + Seek>(reader: &mut R) -> Result<Self> {
        // 1. 读取文件末尾的 Locator Size
        reader.seek(SeekFrom::End(-8))?;
        
        let mut size_tag = [0u8; 4];
        reader.read_exact(&mut size_tag)?;
        
        if &size_tag != TAG_LOCATOR_SIZE {
            return Err(CryptoError::InvalidLocator(
                format!("Expected 'DLSZ' tag, got {:?}", size_tag)
            ));
        }
        
        let locator_size = reader.read_u32::<LittleEndian>()? as i64;
        
        // 2. 跳转到 Locator 开始位置
        reader.seek(SeekFrom::End(-locator_size))?;
        
        // 3. 验证 HLCT 标签
        let mut locator_tag = [0u8; 4];
        reader.read_exact(&mut locator_tag)?;
        
        if &locator_tag != TAG_LOCATOR {
            return Err(CryptoError::InvalidLocator(
                format!("Expected 'HLCT' tag, got {:?}", locator_tag)
            ));
        }
        
        // 4. 解析各字段
        let mut locator = Locator {
            version: 0,
            directory_position: 0,
            directory_size: 0,
            reserved1: 0,
            reserved2: 0,
            flags: 0,
            salt: [0u8; 16],
            hint: String::new(),
        };
        
        // 读取到末尾 -8 位置 (DLSZ 之前)
        let end_pos = reader.seek(SeekFrom::End(-8))?;
        let mut current_pos = reader.seek(SeekFrom::End(-locator_size + 4))?;
        
        while current_pos < end_pos {
            let mut tag = [0u8; 4];
            if reader.read_exact(&mut tag).is_err() {
                break;
            }
            
            match &tag {
                t if t == TAG_VERSION => {
                    locator.version = reader.read_u32::<LittleEndian>()?;
                }
                t if t == TAG_LOCATION => {
                    locator.directory_position = reader.read_u64::<LittleEndian>()?;
                    locator.directory_size = reader.read_u64::<LittleEndian>()?;
                    locator.reserved1 = reader.read_u64::<LittleEndian>()?;
                    locator.reserved2 = reader.read_u64::<LittleEndian>()?;
                }
                t if t == TAG_FLAGS => {
                    locator.flags = reader.read_u32::<LittleEndian>()?;
                }
                t if t == TAG_SALT => {
                    reader.read_exact(&mut locator.salt)?;
                }
                t if t == TAG_HINT => {
                    let hint_len = reader.read_u16::<LittleEndian>()? as usize;
                    let mut hint_bytes = vec![0u8; hint_len];
                    reader.read_exact(&mut hint_bytes)?;
                    locator.hint = String::from_utf8(hint_bytes)?;
                }
                _ => {
                    // 未知标签，尝试跳过
                    // 读取下一个可能的长度字段
                }
            }
            
            current_pos = reader.stream_position()?;
        }
        
        Ok(locator)
    }
    
    /// 获取 AES 密钥长度 (bits)
    pub fn aes_key_bits(&self) -> u16 {
        match (self.flags >> 8) & 0xFF {
            0x01 => 128,
            0x02 => 192,
            0x03 => 256,
            _ => 128, // 默认 AES-128
        }
    }
    
    /// 是否启用文件加密
    pub fn encrypt_files(&self) -> bool {
        self.flags & FLAG_ENCRYPT_FILES != 0
    }
    
    /// 是否启用目录加密
    pub fn encrypt_directory(&self) -> bool {
        self.flags & FLAG_ENCRYPT_DIRECTORY != 0
    }
    
    /// 是否启用文件 HMAC
    pub fn hmac_files(&self) -> bool {
        self.flags & FLAG_HMAC_FILES != 0
    }
    
    /// 是否启用目录 HMAC
    pub fn hmac_directory(&self) -> bool {
        self.flags & FLAG_HMAC_DIRECTORY != 0
    }
    
    /// 是否启用压缩
    pub fn compress_files(&self) -> bool {
        self.flags & FLAG_COMPRESS_FILES != 0
    }
}

impl std::fmt::Display for Locator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "=== Locator Info ===")?;
        writeln!(f, "Version: 0x{:08X}", self.version)?;
        writeln!(f, "Directory Position: {}", self.directory_position)?;
        writeln!(f, "Directory Size: {}", self.directory_size)?;
        writeln!(f, "Flags: 0x{:08X}", self.flags)?;
        writeln!(f, "  - AES Key: {}-bit", self.aes_key_bits())?;
        writeln!(f, "  - Encrypt Files: {}", self.encrypt_files())?;
        writeln!(f, "  - Encrypt Directory: {}", self.encrypt_directory())?;
        writeln!(f, "  - HMAC Files: {}", self.hmac_files())?;
        writeln!(f, "  - HMAC Directory: {}", self.hmac_directory())?;
        writeln!(f, "  - Compress: {}", self.compress_files())?;
        writeln!(f, "Salt: {:02X?}", self.salt)?;
        writeln!(f, "Hint: \"{}\"", self.hint)?;
        Ok(())
    }
}
