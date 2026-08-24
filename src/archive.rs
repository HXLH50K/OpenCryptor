//! Archive parsing and decryption module
//!
//! Full decryption workflow for .crypto/.ocrypto files

use std::fs::File;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use byteorder::{LittleEndian, ReadBytesExt};
use flate2::read::ZlibDecoder;
use indicatif::{ProgressBar, ProgressStyle};

use crate::constants::*;
use crate::crypto::{derive_master_key, verify_password_with_directory, verify_password_without_directory, SessionKeyBlock};
use crate::error::{CryptoError, Result};
use crate::locator::Locator;

const DECRYPT_BUFFER_SIZE: usize = 1024 * 1024;

/// Fixed-memory reader that decrypts AES-CBC ciphertext as it is consumed.
///
/// Compressed archive entries must be fed to `ZlibDecoder` incrementally. The
/// previous implementation collected the entire decrypted compressed stream in
/// a growing `Vec`, which could temporarily use several times the entry size.
struct StreamingDecryptReader<'a, 'cb, F>
where
    F: Fn(u64, u64),
{
    input: &'a mut File,
    session_key: &'a [u8],
    current_iv: [u8; 16],
    encrypted_remaining: usize,
    plaintext_remaining: usize,
    buffer: Vec<u8>,
    buffer_pos: usize,
    buffer_len: usize,
    encrypted_processed: u64,
    total_work: u64,
    progress: Option<&'cb ProgressBar>,
    callback: &'cb Option<F>,
}

impl<'a, 'cb, F> StreamingDecryptReader<'a, 'cb, F>
where
    F: Fn(u64, u64),
{
    fn refill(&mut self) -> io::Result<bool> {
        self.buffer_pos = 0;
        self.buffer_len = 0;

        if self.encrypted_remaining == 0 || self.plaintext_remaining == 0 {
            return Ok(false);
        }

        let to_read = self.encrypted_remaining.min(DECRYPT_BUFFER_SIZE);
        if to_read & 15 != 0 {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "encrypted data is not AES block aligned",
            ));
        }

        self.input.read_exact(&mut self.buffer[..to_read])?;
        let next_iv: [u8; 16] = self.buffer[to_read - 16..to_read]
            .try_into()
            .expect("slice length is fixed");

        crate::crypto::aes_decrypt_no_padding_inplace(
            self.session_key,
            &self.current_iv,
            &mut self.buffer[..to_read],
        )
        .map_err(|error| io::Error::new(ErrorKind::InvalidData, error.to_string()))?;

        self.current_iv = next_iv;
        self.encrypted_remaining -= to_read;
        self.encrypted_processed += to_read as u64;

        self.buffer_len = self.plaintext_remaining.min(to_read);
        self.plaintext_remaining -= self.buffer_len;

        if let Some(progress) = self.progress {
            progress.set_position(self.encrypted_processed);
        }
        if let Some(callback) = self.callback {
            callback(self.encrypted_processed, self.total_work);
        }

        Ok(self.buffer_len > 0)
    }
}

impl<F> Read for StreamingDecryptReader<'_, '_, F>
where
    F: Fn(u64, u64),
{
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if output.is_empty() {
            return Ok(0);
        }

        if self.buffer_pos == self.buffer_len && !self.refill()? {
            return Ok(0);
        }

        let available = self.buffer_len - self.buffer_pos;
        let to_copy = available.min(output.len());
        output[..to_copy]
            .copy_from_slice(&self.buffer[self.buffer_pos..self.buffer_pos + to_copy]);
        self.buffer_pos += to_copy;
        Ok(to_copy)
    }
}

/// File entry information
#[derive(Debug, Clone)]
pub struct FileEntry {
    /// File name
    pub name: String,
    /// Whether this is a directory
    pub is_directory: bool,
    /// Original file size
    pub original_size: u64,
    /// Encrypted size
    pub encrypted_size: u64,
    /// File data offset in archive (local header position)
    pub data_offset: u64,
    /// Compressed size (0 = not compressed)
    pub compressed_size: u64,
}

/// Archive decryptor
pub struct ArchiveDecryptor {
    file: File,
    locator: Locator,
    master_key: Vec<u8>,
}

impl ArchiveDecryptor {
    /// Open .crypto file and verify password
    pub fn open<P: AsRef<Path>>(path: P, password: &str) -> Result<Self> {
        let mut file = File::open(path.as_ref())?;
        
        // 1. Validate Magic Header
        let mut magic = [0u8; 4];
        file.read_exact(&mut magic)?;
        
        if &magic != MAGIC_HEADER {
            return Err(CryptoError::InvalidMagicHeader);
        }
        
        // 2. Read Locator
        let mut locator = Locator::from_reader(&mut file)?;
        
        // 3. Derive Master Key
        let master_key = derive_master_key(password, &locator.salt, locator.aes_key_bits());
        
        // 4. Verify password
        if locator.encrypt_directory() || locator.encrypt_files() {
            if locator.encrypt_directory() {
                // When encryptDirectory=YES, decrypt 32 bytes to get real directory_position and directory_size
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
                
                // Update locator with real values
                locator.directory_position = dir_pos;
                locator.directory_size = dir_size;
            } else {
                // When encryptDirectory=NO but encryptFiles=YES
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
    
    /// List all files in archive
    pub fn list_files(&mut self) -> Result<Vec<FileEntry>> {
        // Seek to central directory
        self.file.seek(SeekFrom::Start(self.locator.directory_position))?;
        
        let mut entries = Vec::new();
        let dir_end = self.locator.directory_position + self.locator.directory_size;
        
        // If directory is encrypted, decrypt first
        if self.locator.encrypt_directory() {
            let encrypted_dir = self.read_encrypted_directory()?;
            entries = self.parse_directory_entries(&encrypted_dir)?;
        } else {
            // Parse directly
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
    
    /// Read encrypted central directory (streaming decryption)
    fn read_encrypted_directory(&mut self) -> Result<Vec<u8>> {
        self.file.seek(SeekFrom::Start(self.locator.directory_position))?;
        
        // Calculate session key block size
        let has_hmac = self.locator.hmac_directory();
        let session_block_size = if has_hmac {
            16 + 16 + self.master_key.len() // HMAC key + IV + session key
        } else {
            16 + self.master_key.len() // IV + session key
        };
        let aligned_size = ((session_block_size + 15) / 16) * 16;
        
        let mut session_encrypted = vec![0u8; aligned_size];
        self.file.read_exact(&mut session_encrypted)?;
        
        let session = if has_hmac {
            SessionKeyBlock::decrypt_with_hmac(&self.master_key, &session_encrypted)?
        } else {
            SessionKeyBlock::decrypt_without_hmac(&self.master_key, &session_encrypted)?
        };
        
        // Directory size is plaintext size, compute encrypted size (16-byte aligned)
        let plaintext_size = self.locator.directory_size as usize;
        let ciphertext_size = ((plaintext_size + 15) / 16) * 16;
        
        // Read encrypted directory data
        let mut encrypted_dir = vec![0u8; ciphertext_size];
        self.file.read_exact(&mut encrypted_dir)?;
        
        // Decrypt (no-padding mode)
        let decrypted = crate::crypto::aes_decrypt_no_padding(&session.session_key, &session.iv, &encrypted_dir)?;
        
        // Truncate to actual plaintext size (remove padding)
        let decrypted = decrypted[..plaintext_size].to_vec();
        
        Ok(decrypted)
    }
    
    /// Parse directory entries
    fn parse_directory_entries(&self, data: &[u8]) -> Result<Vec<FileEntry>> {
        let mut entries = Vec::new();
        let mut cursor = std::io::Cursor::new(data);
        
        while cursor.position() < data.len() as u64 {
            // Read record tag
            let mut tag = [0u8; 4];
            if cursor.read_exact(&mut tag).is_err() {
                break;
            }
            
            if &tag != TAG_DIRECTORY {
                break;
            }
            
            // Read record size
            let record_size = cursor.read_u32::<LittleEndian>()? as u64;
            
            // Check if enough data remains
            let remaining = data.len() as u64 - cursor.position();
            if record_size > remaining {
                break;
            }
            
            // Read record content
            let mut record_data = vec![0u8; record_size as usize];
            cursor.read_exact(&mut record_data)?;
            
            let entry = Self::parse_single_entry_tlv(&record_data)?;
            entries.push(entry);
        }
        
        Ok(entries)
    }
    
    /// Parse single directory entry (TLV format)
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
    
    /// Read single directory entry (unencrypted mode)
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
    
    /// Decrypt single file to specified path
    pub fn extract_file(&mut self, entry: &FileEntry, output_dir: &Path) -> Result<PathBuf> {
        self.extract_file_with_progress(entry, output_dir, false)
    }
    
    /// Decrypt single file to specified path (with CLI progress bar)
    pub fn extract_file_with_progress(&mut self, entry: &FileEntry, output_dir: &Path, show_progress: bool) -> Result<PathBuf> {
        self.extract_file_impl(entry, output_dir, show_progress, None::<fn(u64, u64)>)
    }

    /// Decrypt single file with per-chunk progress callback.
    /// Callback receives (bytes_processed, total_encrypted_bytes).
    pub fn extract_file_with_callback<F: Fn(u64, u64)>(&mut self, entry: &FileEntry, output_dir: &Path, callback: F) -> Result<PathBuf> {
        self.extract_file_impl(entry, output_dir, false, Some(callback))
    }

    fn extract_file_impl<F: Fn(u64, u64)>(&mut self, entry: &FileEntry, output_dir: &Path, show_progress: bool, callback: Option<F>) -> Result<PathBuf> {
        // Process path: strip leading /
        let clean_name = entry.name.trim_start_matches('/');
        let output_path = output_dir.join(clean_name);
        
        if entry.is_directory {
            std::fs::create_dir_all(&output_path)?;
            return Ok(output_path);
        }
        
        // Ensure parent directory exists
        if let Some(parent) = output_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        
        // Seek to file position
        self.file.seek(SeekFrom::Start(entry.data_offset))?;
        
        if self.locator.encrypt_files() {
            // Encrypted mode: session key block + encrypted local header + encrypted file data
            self.extract_encrypted_file_impl(entry, &output_path, show_progress, &callback)?;
        } else {
            // Unencrypted mode: local header + file data
            self.extract_plain_file(entry, &output_path)?;
        }
        
        Ok(output_path)
    }
    
    /// Decrypt encrypted file (streaming, memory-optimized, with optional progress)
    ///
    /// Uses fixed-size buffer (1 MB) for chunked read, decrypt, decompress, write
    fn extract_encrypted_file_impl<F: Fn(u64, u64)>(&mut self, entry: &FileEntry, output_path: &Path, show_progress: bool, callback: &Option<F>) -> Result<()> {
        // Calculate session key block size
        let has_hmac = self.locator.hmac_files();
        let session_block_size = if has_hmac {
            16 + 16 + self.master_key.len()
        } else {
            16 + self.master_key.len()
        };
        let aligned_size = ((session_block_size + 15) / 16) * 16;
        
        // Read and decrypt session key block
        let mut session_encrypted = vec![0u8; aligned_size];
        self.file.read_exact(&mut session_encrypted)?;
        
        let session = if has_hmac {
            SessionKeyBlock::decrypt_with_hmac(&self.master_key, &session_encrypted)?
        } else {
            SessionKeyBlock::decrypt_without_hmac(&self.master_key, &session_encrypted)?
        };
        
        // Read and decrypt first block to get local header info
        let mut first_block_encrypted = vec![0u8; 16];
        self.file.read_exact(&mut first_block_encrypted)?;
        let first_block = crate::crypto::aes_decrypt_no_padding(&session.session_key, &session.iv, &first_block_encrypted)?;
        
        let tag = &first_block[0..4];
        if tag != TAG_LOCAL_FILE {
            return Err(CryptoError::InvalidFormat(format!("Expected HDLC tag, got {:?}", tag)));
        }
        
        let local_header_size = u32::from_le_bytes([first_block[4], first_block[5], first_block[6], first_block[7]]) as usize;
        
        // Calculate total aligned local header size
        let total_header_with_tag = 8 + local_header_size;
        let total_header_aligned = ((total_header_with_tag + 15) / 16) * 16;
        let _remaining_header_size = total_header_aligned - 16;
        
        // File data size
        let data_size = if entry.compressed_size > 0 {
            entry.compressed_size as usize
        } else {
            entry.original_size as usize
        };
        let encrypted_data_size = ((data_size + 15) / 16) * 16;
        
        // Create output file (direct write, no BufWriter to reduce memory)
        let mut output_file = File::create(output_path)?;
        
        // Reposition and read local header to get correct IV
        self.file.seek(SeekFrom::Start(entry.data_offset + aligned_size as u64))?;
        let mut local_header_encrypted = vec![0u8; total_header_aligned];
        self.file.read_exact(&mut local_header_encrypted)?;
        
        // Get last ciphertext block as next data IV
        let mut current_iv: [u8; 16] = local_header_encrypted[local_header_encrypted.len()-16..].try_into().unwrap();
        
        // Compressed entries have two substantial stages: decrypting the
        // compressed stream and decompressing/writing the original bytes.
        let total_work = if entry.compressed_size > 0 {
            (encrypted_data_size as u64).saturating_add(entry.original_size)
        } else {
            encrypted_data_size as u64
        };

        // Create progress bar
        let progress = if show_progress {
            let pb = ProgressBar::new(total_work);
            pb.set_style(ProgressStyle::default_bar()
                .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({bytes_per_sec}, ETA: {eta})")
                .unwrap()
                .progress_chars("#>-"));
            Some(pb)
        } else {
            None
        };
        
        // Stream read and decrypt file data
        let mut remaining = encrypted_data_size;
        
        // If decompression needed, use streaming
        if entry.compressed_size > 0 {
            // Stream decryption directly into zlib. Memory remains bounded by
            // the 1 MiB decrypt buffer plus the 64 KiB output buffer.
            let decrypting_reader = StreamingDecryptReader {
                input: &mut self.file,
                session_key: &session.session_key,
                current_iv,
                encrypted_remaining: encrypted_data_size,
                plaintext_remaining: data_size,
                buffer: vec![0u8; DECRYPT_BUFFER_SIZE],
                buffer_pos: 0,
                buffer_len: 0,
                encrypted_processed: 0,
                total_work,
                progress: progress.as_ref(),
                callback,
            };
            let mut decoder = ZlibDecoder::new(decrypting_reader);
            let mut decompressed_chunk = vec![0u8; 64 * 1024];
            let mut total_written = 0u64;
            loop {
                let n = decoder.read(&mut decompressed_chunk)
                    .map_err(|e| CryptoError::DecompressionFailed(e.to_string()))?;
                if n == 0 {
                    break;
                }
                output_file.write_all(&decompressed_chunk[..n])?;
                total_written += n as u64;

                let completed = (encrypted_data_size as u64)
                    .saturating_add(total_written.min(entry.original_size));
                if let Some(ref pb) = progress {
                    pb.set_position(completed);
                }
                if let Some(ref cb) = callback {
                    cb(completed, total_work);
                }
            }

            if total_written != entry.original_size {
                return Err(CryptoError::DecompressionFailed(format!(
                    "size mismatch: expected {} bytes, wrote {} bytes",
                    entry.original_size, total_written
                )));
            }
        } else {
            // No decompression, stream write directly (in-place decryption, zero-copy)
            let mut total_written = 0usize;
            // Pre-allocate fixed buffer, reuse to avoid repeated allocation
            let mut buffer = vec![0u8; DECRYPT_BUFFER_SIZE];
            // Periodic flush counter (every 64 MB to reduce memory pressure)
            let mut bytes_since_flush = 0usize;
            const FLUSH_INTERVAL: usize = 64 * 1024 * 1024; // 64 MB
            
            while remaining > 0 && total_written < data_size {
                let to_read = remaining.min(DECRYPT_BUFFER_SIZE);
                
                // Read directly into pre-allocated buffer
                let actually_read = self.file.read(&mut buffer[..to_read])?;
                if actually_read == 0 {
                    break;
                }
                
                // Ensure 16-byte alignment
                let aligned_chunk_size = (actually_read / 16) * 16;
                if aligned_chunk_size == 0 {
                    break;
                }
                
                // Save last ciphertext block for next IV (save before decryption!)
                let next_iv: [u8; 16] = buffer[aligned_chunk_size-16..aligned_chunk_size].try_into().unwrap();
                
                // In-place decryption（zero-copy）
                crate::crypto::aes_decrypt_no_padding_inplace(&session.session_key, &current_iv, &mut buffer[..aligned_chunk_size])?;
                current_iv = next_iv;
                
                // Write (do not exceed data_size)
                let to_write = (data_size - total_written).min(aligned_chunk_size);
                output_file.write_all(&buffer[..to_write])?;
                total_written += to_write;
                remaining -= aligned_chunk_size;
                bytes_since_flush += to_write;
                
                // Periodic flush to reduce memory pressure
                if bytes_since_flush >= FLUSH_INTERVAL {
                    output_file.sync_data()?;
                    bytes_since_flush = 0;
                }
                
                // Update progress
                if let Some(ref pb) = progress {
                    pb.set_position((encrypted_data_size - remaining) as u64);
                }
                if let Some(ref cb) = callback {
                    cb((encrypted_data_size - remaining) as u64, encrypted_data_size as u64);
                }
            }
        }
        
        // Finish progress bar
        if let Some(pb) = progress {
            pb.finish_with_message("Done");
        }
        
        Ok(())
    }
    
    /// Extract unencrypted file
    fn extract_plain_file(&mut self, entry: &FileEntry, output_path: &Path) -> Result<()> {
        // Read local header
        let mut tag = [0u8; 4];
        self.file.read_exact(&mut tag)?;
        if &tag != TAG_LOCAL_FILE {
            return Err(CryptoError::InvalidFormat("Expected HDLC tag".to_string()));
        }
        
        let local_header_size = self.file.read_u32::<LittleEndian>()? as usize;
        self.file.seek(SeekFrom::Current(local_header_size as i64))?;
        
        // Read file data
        let data_size = entry.original_size as usize;
        let mut data = vec![0u8; data_size];
        self.file.read_exact(&mut data)?;
        
        // Write file
        let mut output_file = File::create(output_path)?;
        output_file.write_all(&data)?;
        
        Ok(())
    }
    
    /// Decrypt all files to specified directory
    pub fn extract_all(&mut self, output_dir: &Path) -> Result<Vec<PathBuf>> {
        self.extract_all_with_options(output_dir, false, false, false)
    }
    
    /// Decrypt all files to specified directory(with progress)
    pub fn extract_all_with_progress(&mut self, output_dir: &Path, show_progress: bool) -> Result<Vec<PathBuf>> {
        self.extract_all_with_options(output_dir, show_progress, false, false)
    }
    
    /// Decrypt all files to specified directory (with options)
    ///
    /// # Arguments
    /// - `output_dir`: Output directory
    /// - `show_progress`: Show progress bar
    /// - `overwrite`: Overwrite existing files
    /// - `skip`: Skip existing files (takes precedence over overwrite)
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
            // Calculate output path
            let clean_name = entry.name.trim_start_matches('/');
            let output_path = output_dir.join(clean_name);
            
            // Check if file exists (skip for directories)
            if !entry.is_directory && output_path.exists() {
                if skip {
                    // Skip existing file
                    continue;
                } else if !overwrite {
                    // Neither skip nor overwrite, return error
                    return Err(crate::error::CryptoError::FileExists(output_path.clone()));
                }
                // When overwrite=true, continue to overwrite
            }
            
            let path = self.extract_file_with_progress(entry, output_dir, show_progress)?;
            extracted.push(path);
        }

        Ok(extracted)
    }
    
    /// Get total encrypted size (for progress calculation)
    pub fn get_total_encrypted_size(&mut self) -> Result<u64> {
        let entries = self.list_files()?;
        Ok(entries.iter().map(|e| e.encrypted_size).sum())
    }
}

/// Quickly read file hint and info (no password needed)
pub fn read_hint<P: AsRef<Path>>(path: P) -> Result<(String, Locator)> {
    let mut file = File::open(path.as_ref())?;
    
    // Validate magic header
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic)?;
    
    if &magic != MAGIC_HEADER {
        return Err(CryptoError::InvalidMagicHeader);
    }
    
    // Read locator
    let locator = Locator::from_reader(&mut file)?;
    
    Ok((locator.hint.clone(), locator))
}
