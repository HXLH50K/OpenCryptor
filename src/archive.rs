//! Archive 解析和解密模块
//!
//! 处理 .crypto 文件的完整解密流程

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use byteorder::{LittleEndian, ReadBytesExt};
use flate2::read::ZlibDecoder;

use crate::constants::*;
use crate::crypto::{derive_master_key, verify_password_with_directory, verify_password_without_directory, SessionKeyBlock};
use crate::error::{CryptoError, Result};
use crate::locator::Locator;

/// 文件条目信息
#[derive(Debug, Clone)]
pub struct FileEntry {
    /// 文件名
    pub name: String,
    /// 是否是目录
    pub is_directory: bool,
    /// 原始文件大小
    pub original_size: u64,
    /// 加密后大小
    pub encrypted_size: u64,
    /// 文件数据在 archive 中的偏移
    pub data_offset: u64,
    /// Session Key Block 偏移
    pub session_key_offset: u64,
    /// 压缩后大小 (0 = 未压缩)
    pub compressed_size: u64,
}

/// Archive 解密器
pub struct ArchiveDecryptor {
    reader: BufReader<File>,
    locator: Locator,
    master_key: Vec<u8>,
}

impl ArchiveDecryptor {
    /// 打开 .crypto 文件并验证密码
    pub fn open<P: AsRef<Path>>(path: P, password: &str) -> Result<Self> {
        let file = File::open(path.as_ref())?;
        let mut reader = BufReader::new(file);
        
        // 1. 验证 Magic Header
        let mut magic = [0u8; 4];
        reader.read_exact(&mut magic)?;
        
        if &magic != MAGIC_HEADER {
            return Err(CryptoError::InvalidMagicHeader);
        }
        
        // 2. 读取 Locator
        let mut locator = Locator::from_reader(&mut reader)?;
        
        // 3. 派生 Master Key
        let master_key = derive_master_key(password, &locator.salt, locator.aes_key_bits());
        
        // 4. 验证密码
        if locator.encrypt_directory() || locator.encrypt_files() {
            if locator.encrypt_directory() {
                // 当 encryptDirectory = YES 时，解密 32 字节获取真正的 directory_position 和 directory_size
                let (is_valid, dir_pos, dir_size) = verify_password_with_directory(
                    &master_key,
                    locator.directory_position,
                    locator.directory_size,
                    locator.reserved1,
                    locator.reserved2,
                )?;
                
                if !is_valid {
                    return Err(CryptoError::InvalidPassword);
                }
                
                // 更新 locator 中的真实值
                locator.directory_position = dir_pos;
                locator.directory_size = dir_size;
            } else {
                // 当 encryptDirectory = NO 但 encryptFiles = YES 时
                if !verify_password_without_directory(&master_key, locator.reserved1, locator.reserved2)? {
                    return Err(CryptoError::InvalidPassword);
                }
            }
        }
        
        Ok(Self {
            reader,
            locator,
            master_key,
        })
    }
    
    /// 获取 Locator 信息
    pub fn locator(&self) -> &Locator {
        &self.locator
    }
    
    /// 列出 archive 中的所有文件
    pub fn list_files(&mut self) -> Result<Vec<FileEntry>> {
        // 跳转到 Central Directory
        self.reader.seek(SeekFrom::Start(self.locator.directory_position))?;
        
        let mut entries = Vec::new();
        let dir_end = self.locator.directory_position + self.locator.directory_size;
        
        // 如果目录加密，先解密
        if self.locator.encrypt_directory() {
            let encrypted_dir = self.read_encrypted_directory()?;
            entries = self.parse_directory_entries(&encrypted_dir)?;
        } else {
            // 直接解析
            while self.reader.stream_position()? < dir_end {
                if let Ok(entry) = self.read_directory_entry() {
                    entries.push(entry);
                } else {
                    break;
                }
            }
        }
        
        Ok(entries)
    }
    
    /// 读取加密的 Central Directory
    fn read_encrypted_directory(&mut self) -> Result<Vec<u8>> {
        self.reader.seek(SeekFrom::Start(self.locator.directory_position))?;
        
        // 计算 Session Key Block 大小
        let has_hmac = self.locator.hmac_directory();
        let session_block_size = if has_hmac {
            16 + 16 + self.master_key.len() // HMAC Key + IV + Session Key
        } else {
            16 + self.master_key.len() // IV + Session Key
        };
        let aligned_size = ((session_block_size + 15) / 16) * 16;
        
        let mut session_encrypted = vec![0u8; aligned_size];
        self.reader.read_exact(&mut session_encrypted)?;
        
        let session = if has_hmac {
            SessionKeyBlock::decrypt_with_hmac(&self.master_key, &session_encrypted)?
        } else {
            SessionKeyBlock::decrypt_without_hmac(&self.master_key, &session_encrypted)?
        };
        
        // 如果有 HMAC，跳过目录数据之后的 HMAC (在末尾)
        // 注意: 原版 ENCryptor 中，HMAC 是在解密后计算的，不是在这里跳过
        
        // 读取加密的目录数据
        let dir_data_size = self.locator.directory_size as usize - aligned_size;
        
        let mut encrypted_dir = vec![0u8; dir_data_size];
        self.reader.read_exact(&mut encrypted_dir)?;
        
        // 解密 (使用无 padding 模式)
        let mut decrypted = crate::crypto::aes_decrypt_no_padding(&session.session_key, &session.iv, &encrypted_dir)?;
        
        // 去除 PKCS7 padding
        if !decrypted.is_empty() {
            let padding_len = decrypted[decrypted.len() - 1] as usize;
            if padding_len > 0 && padding_len <= 16 && padding_len <= decrypted.len() {
                decrypted.truncate(decrypted.len() - padding_len);
            }
        }
        
        Ok(decrypted)
    }
    
    /// 解析目录条目
    fn parse_directory_entries(&self, data: &[u8]) -> Result<Vec<FileEntry>> {
        let mut entries = Vec::new();
        let mut cursor = std::io::Cursor::new(data);
        
        while cursor.position() < data.len() as u64 {
            // 读取记录标签
            let mut tag = [0u8; 4];
            if cursor.read_exact(&mut tag).is_err() {
                break;
            }
            
            if &tag != TAG_DIRECTORY {
                // 可能到达末尾或遇到其他数据 (如 padding)
                break;
            }
            
            // 读取记录大小
            let record_size = cursor.read_u32::<LittleEndian>()? as u64;
            
            // 检查是否有足够的数据
            let remaining = data.len() as u64 - cursor.position();
            if record_size > remaining {
                // 记录大小超出可用数据，可能是数据损坏或格式不兼容
                break;
            }
            
            // 读取记录内容
            let mut record_data = vec![0u8; record_size as usize];
            cursor.read_exact(&mut record_data)?;
            
            let entry = Self::parse_single_entry_tlv(&record_data)?;
            entries.push(entry);
        }
        
        Ok(entries)
    }
    
    /// 使用 TLV 格式解析单个目录条目
    fn parse_single_entry_tlv(data: &[u8]) -> Result<FileEntry> {
        let mut entry = FileEntry {
            name: String::new(),
            is_directory: false,
            original_size: 0,
            encrypted_size: 0,
            data_offset: 0,
            session_key_offset: 0,
            compressed_size: 0,
        };
        
        let mut cursor = std::io::Cursor::new(data);
        
        while cursor.position() < data.len() as u64 {
            // 读取字段标签
            let mut tag = [0u8; 4];
            if cursor.read_exact(&mut tag).is_err() {
                break;
            }
            
            // 根据标签解析字段
            match &tag {
                // FTYP - 文件类型
                b"FTYP" => {
                    let file_type = cursor.read_u8()?;
                    entry.is_directory = file_type == 0x01; // 0x00 = regular, 0x01 = directory, 0x02 = symlink
                }
                // FSIZ - 文件大小
                b"FSIZ" => {
                    entry.original_size = cursor.read_u64::<LittleEndian>()?;
                }
                // FPAT - 文件路径
                b"FPAT" => {
                    let path_len = cursor.read_u16::<LittleEndian>()? as usize;
                    let mut path_bytes = vec![0u8; path_len];
                    cursor.read_exact(&mut path_bytes)?;
                    entry.name = String::from_utf8(path_bytes)?;
                }
                // FLCT - 文件位置 (Local Header Position)
                b"FLCT" => {
                    entry.data_offset = cursor.read_u64::<LittleEndian>()?;
                }
                // FCSZ - 压缩后大小
                b"FCSZ" => {
                    entry.compressed_size = cursor.read_u64::<LittleEndian>()?;
                }
                // FFLG - 文件标志
                b"FFLG" => {
                    let _flags = cursor.read_u32::<LittleEndian>()?;
                }
                // FPRM - 权限
                b"FPRM" => {
                    let _perm = cursor.read_u16::<LittleEndian>()?;
                }
                // FOWN - Owner ID
                b"FOWN" => {
                    let _owner = cursor.read_u16::<LittleEndian>()?;
                }
                // FGRP - Group ID
                b"FGRP" => {
                    let _group = cursor.read_u16::<LittleEndian>()?;
                }
                // FMDT - 修改时间
                b"FMDT" => {
                    let _mtime = cursor.read_u64::<LittleEndian>()?;
                }
                // FCDT - 创建时间
                b"FCDT" => {
                    let _ctime = cursor.read_u64::<LittleEndian>()?;
                }
                // FUTI - UTI
                b"FUTI" => {
                    let uti_len = cursor.read_u16::<LittleEndian>()? as usize;
                    let mut uti_bytes = vec![0u8; uti_len];
                    cursor.read_exact(&mut uti_bytes)?;
                }
                // FHMC - HMAC
                b"FHMC" => {
                    let mut hmac = [0u8; 32];
                    cursor.read_exact(&mut hmac)?;
                }
                // FEXA - Extended Attributes
                b"FEXA" => {
                    let attr_size = cursor.read_u32::<LittleEndian>()? as usize;
                    let mut attr_data = vec![0u8; attr_size];
                    cursor.read_exact(&mut attr_data)?;
                }
                // FEXS - Extended Security Options
                b"FEXS" => {
                    let sec_size = cursor.read_u32::<LittleEndian>()? as usize;
                    let mut sec_data = vec![0u8; sec_size];
                    cursor.read_exact(&mut sec_data)?;
                }
                // FLNK - Symlink destination
                b"FLNK" => {
                    let link_len = cursor.read_u16::<LittleEndian>()? as usize;
                    let mut link_bytes = vec![0u8; link_len];
                    cursor.read_exact(&mut link_bytes)?;
                }
                // FPDN - Padding
                b"FPDN" => {
                    let pad_len = cursor.read_u16::<LittleEndian>()? as usize;
                    let mut pad_bytes = vec![0u8; pad_len];
                    cursor.read_exact(&mut pad_bytes)?;
                }
                _ => {
                    // 未知标签，跳过
                    break;
                }
            }
        }
        
        Ok(entry)
    }
    
    /// 读取单个目录条目 (非加密模式)
    fn read_directory_entry(&mut self) -> Result<FileEntry> {
        let mut tag = [0u8; 4];
        self.reader.read_exact(&mut tag)?;
        
        if &tag != TAG_DIRECTORY {
            return Err(CryptoError::InvalidFormat("Expected HDDR tag".to_string()));
        }
        
        let record_size = self.reader.read_u32::<LittleEndian>()? as usize;
        let mut record_data = vec![0u8; record_size];
        self.reader.read_exact(&mut record_data)?;
        
        Self::parse_single_entry_tlv(&record_data)
    }
    
    /// 解密单个文件到指定路径
    pub fn extract_file(&mut self, entry: &FileEntry, output_dir: &Path) -> Result<PathBuf> {
        let output_path = output_dir.join(&entry.name);
        
        if entry.is_directory {
            std::fs::create_dir_all(&output_path)?;
            return Ok(output_path);
        }
        
        // 确保父目录存在
        if let Some(parent) = output_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        
        // 跳转到文件数据位置
        self.reader.seek(SeekFrom::Start(entry.data_offset))?;
        
        // 计算 Session Key Block 大小
        let has_hmac = self.locator.hmac_files();
        let session_block_size = if has_hmac {
            16 + 16 + self.master_key.len() // HMAC Key + IV + Session Key
        } else {
            16 + self.master_key.len() // IV + Session Key
        };
        let aligned_size = ((session_block_size + 15) / 16) * 16;
        
        let mut session_encrypted = vec![0u8; aligned_size];
        self.reader.read_exact(&mut session_encrypted)?;
        
        let session = if has_hmac {
            SessionKeyBlock::decrypt_with_hmac(&self.master_key, &session_encrypted)?
        } else {
            SessionKeyBlock::decrypt_without_hmac(&self.master_key, &session_encrypted)?
        };
        
        // 读取加密数据 (不包含 Session Key Block)
        let data_size = entry.encrypted_size as usize - aligned_size;
        
        let mut encrypted_data = vec![0u8; data_size];
        self.reader.read_exact(&mut encrypted_data)?;
        
        // 解密 (使用无 padding 模式)
        let decrypted = crate::crypto::aes_decrypt_no_padding(&session.session_key, &session.iv, &encrypted_data)?;
        
        // 去除 padding (原版使用 PKCS7 padding)
        let decrypted = if !decrypted.is_empty() {
            let padding_len = decrypted[decrypted.len() - 1] as usize;
            if padding_len > 0 && padding_len <= 16 && padding_len <= decrypted.len() {
                decrypted[..decrypted.len() - padding_len].to_vec()
            } else {
                decrypted
            }
        } else {
            decrypted
        };
        
        // 解压缩 (如果需要)
        let final_data = if self.locator.compress_files() && entry.compressed_size > 0 {
            let mut decoder = ZlibDecoder::new(&decrypted[..]);
            let mut decompressed = Vec::new();
            decoder.read_to_end(&mut decompressed)
                .map_err(|e| CryptoError::DecompressionFailed(e.to_string()))?;
            decompressed
        } else {
            decrypted
        };
        
        // 写入文件
        let mut output_file = File::create(&output_path)?;
        output_file.write_all(&final_data)?;
        
        Ok(output_path)
    }
    
    /// 解密所有文件到指定目录
    pub fn extract_all(&mut self, output_dir: &Path) -> Result<Vec<PathBuf>> {
        let entries = self.list_files()?;
        let mut extracted = Vec::new();
        
        for entry in &entries {
            let path = self.extract_file(entry, output_dir)?;
            extracted.push(path);
        }
        
        Ok(extracted)
    }
}

/// 快速读取文件的 Hint (无需密码)
pub fn read_hint<P: AsRef<Path>>(path: P) -> Result<(String, Locator)> {
    let file = File::open(path.as_ref())?;
    let mut reader = BufReader::new(file);
    
    // 验证 Magic Header
    let mut magic = [0u8; 4];
    reader.read_exact(&mut magic)?;
    
    if &magic != MAGIC_HEADER {
        return Err(CryptoError::InvalidMagicHeader);
    }
    
    // 读取 Locator
    let locator = Locator::from_reader(&mut reader)?;
    
    Ok((locator.hint.clone(), locator))
}
