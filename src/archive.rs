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
    /// 文件数据在 archive 中的偏移 (Local Header Position)
    pub data_offset: u64,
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
    
    /// 读取加密的 Central Directory (流式解密)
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
        
        // directorySize 是明文大小，需要计算加密后的大小（16字节对齐）
        let plaintext_size = self.locator.directory_size as usize;
        let ciphertext_size = ((plaintext_size + 15) / 16) * 16;
        
        // 读取加密的目录数据
        let mut encrypted_dir = vec![0u8; ciphertext_size];
        self.reader.read_exact(&mut encrypted_dir)?;
        
        // 解密 (使用无 padding 模式)
        let decrypted = crate::crypto::aes_decrypt_no_padding(&session.session_key, &session.iv, &encrypted_dir)?;
        
        // 截取到实际的明文大小（去除 padding）
        let decrypted = decrypted[..plaintext_size].to_vec();
        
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
                break;
            }
            
            // 读取记录大小
            let record_size = cursor.read_u32::<LittleEndian>()? as u64;
            
            // 检查是否有足够的数据
            let remaining = data.len() as u64 - cursor.position();
            if record_size > remaining {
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
            compressed_size: 0,
        };
        
        let mut cursor = std::io::Cursor::new(data);
        
        while cursor.position() < data.len() as u64 {
            let mut tag = [0u8; 4];
            if cursor.read_exact(&mut tag).is_err() {
                break;
            }
            
            match &tag {
                b"FTYP" => {
                    let file_type = cursor.read_u8()?;
                    entry.is_directory = file_type == 0x01;
                }
                b"FSIZ" => {
                    entry.original_size = cursor.read_u64::<LittleEndian>()?;
                }
                b"FPAT" => {
                    let path_len = cursor.read_u16::<LittleEndian>()? as usize;
                    let mut path_bytes = vec![0u8; path_len];
                    cursor.read_exact(&mut path_bytes)?;
                    entry.name = String::from_utf8(path_bytes)?;
                }
                b"FLCT" => {
                    entry.data_offset = cursor.read_u64::<LittleEndian>()?;
                }
                b"FCSZ" => {
                    entry.compressed_size = cursor.read_u64::<LittleEndian>()?;
                }
                b"FFLG" => { let _ = cursor.read_u32::<LittleEndian>()?; }
                b"FPRM" => { let _ = cursor.read_u16::<LittleEndian>()?; }
                b"FOWN" => { let _ = cursor.read_u16::<LittleEndian>()?; }
                b"FGRP" => { let _ = cursor.read_u16::<LittleEndian>()?; }
                b"FMDT" | b"TDMF" => { let _ = cursor.read_u64::<LittleEndian>()?; }
                b"FCDT" | b"TCMF" | b"FMCT" | b"TCFM" => { let _ = cursor.read_u64::<LittleEndian>()?; }
                b"FUTI" => {
                    let uti_len = cursor.read_u16::<LittleEndian>()? as usize;
                    let mut uti_bytes = vec![0u8; uti_len];
                    cursor.read_exact(&mut uti_bytes)?;
                }
                b"FHMC" => {
                    let mut hmac = [0u8; 32];
                    cursor.read_exact(&mut hmac)?;
                }
                b"FEXA" => {
                    let attr_size = cursor.read_u32::<LittleEndian>()? as usize;
                    let mut attr_data = vec![0u8; attr_size];
                    cursor.read_exact(&mut attr_data)?;
                }
                b"FEXS" => {
                    let sec_size = cursor.read_u32::<LittleEndian>()? as usize;
                    let mut sec_data = vec![0u8; sec_size];
                    cursor.read_exact(&mut sec_data)?;
                }
                b"FLNK" => {
                    let link_len = cursor.read_u16::<LittleEndian>()? as usize;
                    let mut link_bytes = vec![0u8; link_len];
                    cursor.read_exact(&mut link_bytes)?;
                }
                b"FPDN" => {
                    let pad_len = cursor.read_u16::<LittleEndian>()? as usize;
                    let mut pad_bytes = vec![0u8; pad_len];
                    cursor.read_exact(&mut pad_bytes)?;
                }
                _ => break,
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
    ///
    /// 文件结构 (当 encryptFiles = YES):
    /// [Session Key Block (加密, 用Master Key)] + [Local Header + File Data (加密, 用Session Key)]
    pub fn extract_file(&mut self, entry: &FileEntry, output_dir: &Path) -> Result<PathBuf> {
        // 处理路径：去掉开头的 /
        let clean_name = entry.name.trim_start_matches('/');
        let output_path = output_dir.join(clean_name);
        
        if entry.is_directory {
            std::fs::create_dir_all(&output_path)?;
            return Ok(output_path);
        }
        
        // 确保父目录存在
        if let Some(parent) = output_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        
        // 跳转到文件位置
        self.reader.seek(SeekFrom::Start(entry.data_offset))?;
        
        if self.locator.encrypt_files() {
            // 加密模式：Session Key Block + 加密的 Local Header + 加密的文件数据
            self.extract_encrypted_file(entry, &output_path)?;
        } else {
            // 非加密模式：Local Header + 文件数据
            self.extract_plain_file(entry, &output_path)?;
        }
        
        Ok(output_path)
    }
    
    /// 解密加密文件
    ///
    /// 原版 ENCryptor 使用流式 CBC 解密：
    /// Session Key Block 用 Master Key 单独解密
    /// 然后 Local Header + File Data 作为一个连续的流用 Session Key 解密
    fn extract_encrypted_file(&mut self, entry: &FileEntry, output_path: &Path) -> Result<()> {
        // 计算 Session Key Block 大小
        let has_hmac = self.locator.hmac_files();
        let session_block_size = if has_hmac {
            16 + 16 + self.master_key.len()
        } else {
            16 + self.master_key.len()
        };
        let aligned_size = ((session_block_size + 15) / 16) * 16;
        
        // 读取并解密 Session Key Block
        let mut session_encrypted = vec![0u8; aligned_size];
        self.reader.read_exact(&mut session_encrypted)?;
        
        let session = if has_hmac {
            SessionKeyBlock::decrypt_with_hmac(&self.master_key, &session_encrypted)?
        } else {
            SessionKeyBlock::decrypt_without_hmac(&self.master_key, &session_encrypted)?
        };
        
        // 读取所有加密数据（Local Header + File Data）作为一个连续的流
        // 先读取 16 字节获取 Local Header 大小
        let mut first_block_encrypted = vec![0u8; 16];
        self.reader.read_exact(&mut first_block_encrypted)?;
        
        // 解密第一个块获取 Local Header 信息
        let first_block = crate::crypto::aes_decrypt_no_padding(&session.session_key, &session.iv, &first_block_encrypted)?;
        
        let tag = &first_block[0..4];
        if tag != TAG_LOCAL_FILE {
            return Err(CryptoError::InvalidFormat(format!("Expected HDLC tag, got {:?}", tag)));
        }
        
        let local_header_size = u32::from_le_bytes([first_block[4], first_block[5], first_block[6], first_block[7]]) as usize;
        
        // 计算 Local Header 对齐后的总大小 (tag + size + data)
        let total_header_with_tag = 8 + local_header_size;
        let total_header_aligned = ((total_header_with_tag + 15) / 16) * 16;
        
        // 文件数据大小
        let data_size = if entry.compressed_size > 0 {
            entry.compressed_size as usize
        } else {
            entry.original_size as usize
        };
        let encrypted_data_size = ((data_size + 15) / 16) * 16;
        
        // 读取剩余的加密数据 (Local Header 剩余部分 + File Data)
        let remaining_header_size = total_header_aligned - 16; // 已读取 16 字节
        let total_remaining = remaining_header_size + encrypted_data_size;
        
        let mut remaining_encrypted = vec![0u8; total_remaining];
        self.reader.read_exact(&mut remaining_encrypted)?;
        
        // CBC 模式下，下一个块的 IV 是上一个密文块
        // first_block_encrypted 的最后 16 字节是下一个块的 IV
        let next_iv: [u8; 16] = first_block_encrypted[first_block_encrypted.len()-16..].try_into().unwrap();
        
        // 解密剩余数据
        let remaining_decrypted = crate::crypto::aes_decrypt_no_padding(&session.session_key, &next_iv, &remaining_encrypted)?;
        
        // 跳过 Local Header 剩余部分，提取文件数据
        let file_data_start = remaining_header_size;
        let file_data = &remaining_decrypted[file_data_start..file_data_start + data_size];
        
        // 解压缩
        let final_data = if entry.compressed_size > 0 {
            let mut decoder = ZlibDecoder::new(file_data);
            let mut decompressed = Vec::new();
            decoder.read_to_end(&mut decompressed)
                .map_err(|e| CryptoError::DecompressionFailed(e.to_string()))?;
            decompressed
        } else {
            file_data.to_vec()
        };
        
        // 写入文件
        let mut output_file = File::create(output_path)?;
        output_file.write_all(&final_data)?;
        
        Ok(())
    }
    
    /// 提取非加密文件
    fn extract_plain_file(&mut self, entry: &FileEntry, output_path: &Path) -> Result<()> {
        // 读取 Local Header
        let mut tag = [0u8; 4];
        self.reader.read_exact(&mut tag)?;
        if &tag != TAG_LOCAL_FILE {
            return Err(CryptoError::InvalidFormat("Expected HDLC tag".to_string()));
        }
        
        let local_header_size = self.reader.read_u32::<LittleEndian>()? as usize;
        self.reader.seek(SeekFrom::Current(local_header_size as i64))?;
        
        // 读取文件数据
        let data_size = entry.original_size as usize;
        let mut data = vec![0u8; data_size];
        self.reader.read_exact(&mut data)?;
        
        // 写入文件
        let mut output_file = File::create(output_path)?;
        output_file.write_all(&data)?;
        
        Ok(())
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
