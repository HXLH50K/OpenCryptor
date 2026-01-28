//! Archive 解析和解密模块
//!
//! 处理 .crypto 文件的完整解密流程

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use byteorder::{LittleEndian, ReadBytesExt};
use flate2::read::ZlibDecoder;
use indicatif::{ProgressBar, ProgressStyle};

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
    file: File,
    locator: Locator,
    master_key: Vec<u8>,
}

impl ArchiveDecryptor {
    /// 打开 .crypto 文件并验证密码
    pub fn open<P: AsRef<Path>>(path: P, password: &str) -> Result<Self> {
        let mut file = File::open(path.as_ref())?;
        
        // 1. 验证 Magic Header
        let mut magic = [0u8; 4];
        file.read_exact(&mut magic)?;
        
        if &magic != MAGIC_HEADER {
            return Err(CryptoError::InvalidMagicHeader);
        }
        
        // 2. 读取 Locator
        let mut locator = Locator::from_reader(&mut file)?;
        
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
            file,
            locator,
            master_key,
        })
    }
    
    /// 列出 archive 中的所有文件
    pub fn list_files(&mut self) -> Result<Vec<FileEntry>> {
        // 跳转到 Central Directory
        self.file.seek(SeekFrom::Start(self.locator.directory_position))?;
        
        let mut entries = Vec::new();
        let dir_end = self.locator.directory_position + self.locator.directory_size;
        
        // 如果目录加密，先解密
        if self.locator.encrypt_directory() {
            let encrypted_dir = self.read_encrypted_directory()?;
            entries = self.parse_directory_entries(&encrypted_dir)?;
        } else {
            // 直接解析
            while self.file.stream_position()? < dir_end {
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
        self.file.seek(SeekFrom::Start(self.locator.directory_position))?;
        
        // 计算 Session Key Block 大小
        let has_hmac = self.locator.hmac_directory();
        let session_block_size = if has_hmac {
            16 + 16 + self.master_key.len() // HMAC Key + IV + Session Key
        } else {
            16 + self.master_key.len() // IV + Session Key
        };
        let aligned_size = ((session_block_size + 15) / 16) * 16;
        
        let mut session_encrypted = vec![0u8; aligned_size];
        self.file.read_exact(&mut session_encrypted)?;
        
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
        self.file.read_exact(&mut encrypted_dir)?;
        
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
        self.file.read_exact(&mut tag)?;
        
        if &tag != TAG_DIRECTORY {
            return Err(CryptoError::InvalidFormat("Expected HDDR tag".to_string()));
        }
        
        let record_size = self.file.read_u32::<LittleEndian>()? as usize;
        let mut record_data = vec![0u8; record_size];
        self.file.read_exact(&mut record_data)?;
        
        Self::parse_single_entry_tlv(&record_data)
    }
    
    /// 解密单个文件到指定路径
    ///
    /// 文件结构 (当 encryptFiles = YES):
    /// [Session Key Block (加密, 用Master Key)] + [Local Header + File Data (加密, 用Session Key)]
    pub fn extract_file(&mut self, entry: &FileEntry, output_dir: &Path) -> Result<PathBuf> {
        self.extract_file_with_progress(entry, output_dir, false)
    }
    
    /// 解密单个文件到指定路径（带进度显示）
    pub fn extract_file_with_progress(&mut self, entry: &FileEntry, output_dir: &Path, show_progress: bool) -> Result<PathBuf> {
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
        self.file.seek(SeekFrom::Start(entry.data_offset))?;
        
        if self.locator.encrypt_files() {
            // 加密模式：Session Key Block + 加密的 Local Header + 加密的文件数据
            self.extract_encrypted_file_with_progress(entry, &output_path, show_progress)?;
        } else {
            // 非加密模式：Local Header + 文件数据
            self.extract_plain_file(entry, &output_path)?;
        }
        
        Ok(output_path)
    }
    
    /// 解密加密文件（流式处理，内存优化，带可选进度显示）
    ///
    /// 使用固定大小缓冲区（1 MB），分块读取、解密、解压、写入
    /// 参考 Encrypto 原版的 CommonCrypto 流式实现
    fn extract_encrypted_file_with_progress(&mut self, entry: &FileEntry, output_path: &Path, show_progress: bool) -> Result<()> {
        // 缓冲区大小：1 MB（必须是 16 字节的倍数）
        const BUFFER_SIZE: usize = 1024 * 1024;
        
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
        self.file.read_exact(&mut session_encrypted)?;
        
        let session = if has_hmac {
            SessionKeyBlock::decrypt_with_hmac(&self.master_key, &session_encrypted)?
        } else {
            SessionKeyBlock::decrypt_without_hmac(&self.master_key, &session_encrypted)?
        };
        
        // 读取并解密第一个块获取 Local Header 信息
        let mut first_block_encrypted = vec![0u8; 16];
        self.file.read_exact(&mut first_block_encrypted)?;
        let first_block = crate::crypto::aes_decrypt_no_padding(&session.session_key, &session.iv, &first_block_encrypted)?;
        
        let tag = &first_block[0..4];
        if tag != TAG_LOCAL_FILE {
            return Err(CryptoError::InvalidFormat(format!("Expected HDLC tag, got {:?}", tag)));
        }
        
        let local_header_size = u32::from_le_bytes([first_block[4], first_block[5], first_block[6], first_block[7]]) as usize;
        
        // 计算 Local Header 对齐后的总大小
        let total_header_with_tag = 8 + local_header_size;
        let total_header_aligned = ((total_header_with_tag + 15) / 16) * 16;
        let _remaining_header_size = total_header_aligned - 16;
        
        // 文件数据大小
        let data_size = if entry.compressed_size > 0 {
            entry.compressed_size as usize
        } else {
            entry.original_size as usize
        };
        let encrypted_data_size = ((data_size + 15) / 16) * 16;
        
        // 创建输出文件（直接写入，不使用 BufWriter 以减少内存占用）
        let mut output_file = File::create(output_path)?;
        
        // 重新定位并读取 Local Header 以获取正确的 IV
        self.file.seek(SeekFrom::Start(entry.data_offset + aligned_size as u64))?;
        let mut local_header_encrypted = vec![0u8; total_header_aligned];
        self.file.read_exact(&mut local_header_encrypted)?;
        
        // 获取最后一个密文块作为下一个数据的 IV
        let mut current_iv: [u8; 16] = local_header_encrypted[local_header_encrypted.len()-16..].try_into().unwrap();
        
        // 创建进度条
        let progress = if show_progress {
            let pb = ProgressBar::new(encrypted_data_size as u64);
            pb.set_style(ProgressStyle::default_bar()
                .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({bytes_per_sec}, ETA: {eta})")
                .unwrap()
                .progress_chars("#>-"));
            Some(pb)
        } else {
            None
        };
        
        // 现在流式读取和解密文件数据
        let mut remaining = encrypted_data_size;
        
        // 如果需要解压缩，使用流式解压
        if entry.compressed_size > 0 {
            // 压缩文件：使用固定缓冲区收集解密数据，再解压
            // 注意：对于大型压缩文件，这仍会使用较多内存
            let mut decrypted_buffer = Vec::with_capacity(data_size.min(BUFFER_SIZE * 8)); // 最多预分配 8 MB
            let mut buffer = vec![0u8; BUFFER_SIZE];
            
            while remaining > 0 {
                let to_read = remaining.min(BUFFER_SIZE);
                
                let actually_read = self.file.read(&mut buffer[..to_read])?;
                if actually_read == 0 {
                    break;
                }
                
                // 确保是 16 字节对齐
                let aligned_chunk_size = (actually_read / 16) * 16;
                if aligned_chunk_size == 0 {
                    break;
                }
                
                // 保存最后一个密文块用于下一轮 IV（在解密前保存！）
                let next_iv: [u8; 16] = buffer[aligned_chunk_size-16..aligned_chunk_size].try_into().unwrap();
                
                // 原地解密
                crate::crypto::aes_decrypt_no_padding_inplace(&session.session_key, &current_iv, &mut buffer[..aligned_chunk_size])?;
                current_iv = next_iv;
                
                decrypted_buffer.extend_from_slice(&buffer[..aligned_chunk_size]);
                remaining -= aligned_chunk_size;
                
                // 更新进度
                if let Some(ref pb) = progress {
                    pb.set_position((encrypted_data_size - remaining) as u64);
                }
            }
            
            // 截取到实际数据大小
            if decrypted_buffer.len() > data_size {
                decrypted_buffer.truncate(data_size);
            }
            
            // 解压缩
            let mut decoder = ZlibDecoder::new(&decrypted_buffer[..]);
            let mut decompressed_chunk = vec![0u8; 64 * 1024];
            loop {
                let n = decoder.read(&mut decompressed_chunk)
                    .map_err(|e| CryptoError::DecompressionFailed(e.to_string()))?;
                if n == 0 {
                    break;
                }
                output_file.write_all(&decompressed_chunk[..n])?;
            }
            // 显式释放 decrypted_buffer
            drop(decrypted_buffer);
        } else {
            // 不需要解压缩，直接流式写入（使用原地解密，零拷贝）
            let mut total_written = 0usize;
            // 预分配固定大小的缓冲区，复用以避免重复分配
            let mut buffer = vec![0u8; BUFFER_SIZE];
            // 定期刷新计数器（每 64 MB 刷新一次以减少内存压力）
            let mut bytes_since_flush = 0usize;
            const FLUSH_INTERVAL: usize = 64 * 1024 * 1024; // 64 MB
            
            while remaining > 0 && total_written < data_size {
                let to_read = remaining.min(BUFFER_SIZE);
                
                // 直接读取到预分配的缓冲区
                let actually_read = self.file.read(&mut buffer[..to_read])?;
                if actually_read == 0 {
                    break;
                }
                
                // 确保是 16 字节对齐
                let aligned_chunk_size = (actually_read / 16) * 16;
                if aligned_chunk_size == 0 {
                    break;
                }
                
                // 保存最后一个密文块用于下一轮 IV（在解密前保存！）
                let next_iv: [u8; 16] = buffer[aligned_chunk_size-16..aligned_chunk_size].try_into().unwrap();
                
                // 原地解密（零拷贝）
                crate::crypto::aes_decrypt_no_padding_inplace(&session.session_key, &current_iv, &mut buffer[..aligned_chunk_size])?;
                current_iv = next_iv;
                
                // 写入（注意不要超过 data_size）
                let to_write = (data_size - total_written).min(aligned_chunk_size);
                output_file.write_all(&buffer[..to_write])?;
                total_written += to_write;
                remaining -= aligned_chunk_size;
                bytes_since_flush += to_write;
                
                // 定期刷新以减少内存压力
                if bytes_since_flush >= FLUSH_INTERVAL {
                    output_file.sync_data()?;
                    bytes_since_flush = 0;
                }
                
                // 更新进度
                if let Some(ref pb) = progress {
                    pb.set_position((encrypted_data_size - remaining) as u64);
                }
            }
        }
        
        // 完成进度条
        if let Some(pb) = progress {
            pb.finish_with_message("完成");
        }
        
        Ok(())
    }
    
    /// 提取非加密文件
    fn extract_plain_file(&mut self, entry: &FileEntry, output_path: &Path) -> Result<()> {
        // 读取 Local Header
        let mut tag = [0u8; 4];
        self.file.read_exact(&mut tag)?;
        if &tag != TAG_LOCAL_FILE {
            return Err(CryptoError::InvalidFormat("Expected HDLC tag".to_string()));
        }
        
        let local_header_size = self.file.read_u32::<LittleEndian>()? as usize;
        self.file.seek(SeekFrom::Current(local_header_size as i64))?;
        
        // 读取文件数据
        let data_size = entry.original_size as usize;
        let mut data = vec![0u8; data_size];
        self.file.read_exact(&mut data)?;
        
        // 写入文件
        let mut output_file = File::create(output_path)?;
        output_file.write_all(&data)?;
        
        Ok(())
    }
    
    /// 解密所有文件到指定目录
    pub fn extract_all(&mut self, output_dir: &Path) -> Result<Vec<PathBuf>> {
        self.extract_all_with_options(output_dir, false, false, false)
    }
    
    /// 解密所有文件到指定目录（带进度显示）
    pub fn extract_all_with_progress(&mut self, output_dir: &Path, show_progress: bool) -> Result<Vec<PathBuf>> {
        self.extract_all_with_options(output_dir, show_progress, false, false)
    }
    
    /// 解密所有文件到指定目录（带选项）
    ///
    /// # 参数
    /// - `output_dir`: 输出目录
    /// - `show_progress`: 是否显示进度条
    /// - `overwrite`: 覆盖已存在的文件
    /// - `skip`: 跳过已存在的文件（优先于 overwrite）
    pub fn extract_all_with_options(
        &mut self,
        output_dir: &Path,
        show_progress: bool,
        overwrite: bool,
        skip: bool,
    ) -> Result<Vec<PathBuf>> {
        let entries = self.list_files()?;
        let mut extracted = Vec::new();
        
        for entry in &entries {
            // 计算输出路径
            let clean_name = entry.name.trim_start_matches('/');
            let output_path = output_dir.join(clean_name);
            
            // 检查文件是否存在（目录不检查）
            if !entry.is_directory && output_path.exists() {
                if skip {
                    // 跳过已存在的文件
                    continue;
                } else if !overwrite {
                    // 既不跳过也不覆盖，返回错误
                    return Err(crate::error::CryptoError::FileExists(output_path.clone()));
                }
                // overwrite = true 时继续执行，会覆盖文件
            }
            
            let path = self.extract_file_with_progress(entry, output_dir, show_progress)?;
            extracted.push(path);
        }

        Ok(extracted)
    }
    
    /// 获取所有文件的总加密大小（用于进度计算）
    pub fn get_total_encrypted_size(&mut self) -> Result<u64> {
        let entries = self.list_files()?;
        Ok(entries.iter().map(|e| e.encrypted_size).sum())
    }
}

/// 快速读取文件的 Hint (无需密码)
pub fn read_hint<P: AsRef<Path>>(path: P) -> Result<(String, Locator)> {
    let mut file = File::open(path.as_ref())?;
    
    // 验证 Magic Header
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic)?;
    
    if &magic != MAGIC_HEADER {
        return Err(CryptoError::InvalidMagicHeader);
    }
    
    // 读取 Locator
    let locator = Locator::from_reader(&mut file)?;
    
    Ok((locator.hint.clone(), locator))
}
