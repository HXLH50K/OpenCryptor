//! Archive encryption module
//!
//! Creates .crypto/.ocrypto files compatible with MacPaw Encrypto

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

/// Encryption options
#[derive(Debug, Clone)]
pub struct EncryptOptions {
    /// AES key length (128, 192, 256)
    pub key_bits: u16,
    /// Password hint
    pub hint: String,
    /// Whether to compress
    pub compress: bool,
    /// Whether to enable HMAC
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

/// File record (for central directory)
#[derive(Debug, Clone)]
struct FileRecord {
    /// File name (relative path)
    name: String,
    /// Whether this is a directory
    is_directory: bool,
    /// Original size
    original_size: u64,
    /// Encrypted size
    #[allow(dead_code)]
    encrypted_size: u64,
    /// Compressed size (0 = not compressed)
    compressed_size: u64,
    /// Local header position in file
    local_header_pos: u64,
}

/// Archive encryptor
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
    /// Create new encrypted archive
    pub fn create<P: AsRef<Path>>(
        output_path: P,
        password: &str,
        options: EncryptOptions,
    ) -> Result<Self> {
        let output_path = output_path.as_ref().to_path_buf();
        let mut output_file = File::create(&output_path)?;

        // Write magic header
        output_file.write_all(MAGIC_HEADER)?;

        // Generate salt and master key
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

    /// Add file to archive
    pub fn add_file<P: AsRef<Path>>(&mut self, path: P, archive_name: &str, show_progress: bool) -> Result<()> {
        let path = path.as_ref();

        if path.is_dir() {
            self.add_directory(archive_name)?;
        } else {
            self.add_single_file(path, archive_name, show_progress)?;
        }

        Ok(())
    }

    /// Add directory entry
    fn add_directory(&mut self, name: &str) -> Result<()> {
        let record = FileRecord {
            name: name.to_string(),
            is_directory: true,
            original_size: 0,
            encrypted_size: 0,
            compressed_size: 0,
            local_header_pos: self.current_position,
        };

        // Directories do not need local header data
        self.file_records.push(record);
        Ok(())
    }

    /// Add single file
    ///
    /// File structure (encrypted mode):
    /// [Session Key Block (encrypted, with master key)] + [Local Header (encrypted)] + [File Data (encrypted, IV chained)]
    ///
    /// Note: local header and file data share session key, but IV is chained:
    /// - Local header uses session.iv
    /// - File data uses last 16 bytes of local header ciphertext as IV
    fn add_single_file<P: AsRef<Path>>(
        &mut self,
        path: P,
        archive_name: &str,
        show_progress: bool,
    ) -> Result<()> {
        self.add_single_file_with_callback(path, archive_name, show_progress, 0, &None::<fn(u64, u64)>)
    }

    /// Add single file with optional progress callback.
    /// Callback receives (bytes_read_so_far, total_file_size).
    fn add_single_file_with_callback<P: AsRef<Path>, F: Fn(u64, u64)>(
        &mut self,
        path: P,
        archive_name: &str,
        show_progress: bool,
        total_for_callback: u64,
        callback: &Option<F>,
    ) -> Result<()> {
        // Buffer size: 1 MB (must be a multiple of 16 bytes)
        const BUFFER_SIZE: usize = 1024 * 1024;
        
        let path = path.as_ref();
        let mut input_file = File::open(path)?;
        let original_size = input_file.metadata()?.len();

        // Create progress bar (same style as decryption)
        let progress = if show_progress && original_size > 1024 * 1024 {
            // Only show progress bar for files > 1MB
            let pb = ProgressBar::new(original_size);
            pb.set_style(ProgressStyle::default_bar()
                .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({bytes_per_sec}, ETA: {eta})")
                .unwrap()
                .progress_chars("#>-"));
            Some(pb)
        } else {
            None
        };

        // Record local header position
        let local_header_pos = self.current_position;

        // Generate session key block
        let key_size = self.master_key.len();
        let session_block = SessionKeyBlock::generate(key_size, self.options.use_hmac);

        // Encrypt and write session key block
        let encrypted_session_block = session_block.encrypt(&self.master_key, self.options.use_hmac)?;
        self.output_file.write_all(&encrypted_session_block)?;
        self.current_position += encrypted_session_block.len() as u64;

        // Build local header plaintext
        let local_header_content = self.build_local_header(archive_name)?;
        
        // Build complete local header: HDLC + size + content
        let mut local_header_plaintext = Vec::new();
        local_header_plaintext.extend_from_slice(TAG_LOCAL_FILE);
        local_header_plaintext.extend_from_slice(&(local_header_content.len() as u32).to_le_bytes());
        local_header_plaintext.extend_from_slice(&local_header_content);
        
        // Pad local header to 16-byte alignment
        let header_padding = (16 - (local_header_plaintext.len() % 16)) % 16;
        local_header_plaintext.extend(std::iter::repeat(0u8).take(header_padding));
        
        // Encrypt local header with session key and IV (no padding, already manually padded)
        let encrypted_header = aes_encrypt_no_padding(
            &session_block.session_key,
            &session_block.iv,
            &local_header_plaintext,
        )?;
        
        // Write encrypted local header
        self.output_file.write_all(&encrypted_header)?;
        self.current_position += encrypted_header.len() as u64;
        
        // Get last 16 bytes of local header ciphertext as file data IV (CBC chaining)
        let mut current_iv: [u8; 16] = encrypted_header[encrypted_header.len()-16..].try_into().unwrap();
        
        // Choose processing based on compression setting
        let (encrypted_size, compressed_size) = if self.options.compress {
            // Compression mode: compress first then encrypt (cannot stream)
            let mut file_data = Vec::new();
            input_file.read_to_end(&mut file_data)?;
            
            if let Some(ref pb) = progress {
                pb.set_position(original_size / 2);
            }
            
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(&file_data)?;
            let compressed = encoder.finish()?;
            let comp_size = compressed.len() as u64;
            
            // Encrypt compressed data
            let encrypted_file_data = aes_encrypt(
                &session_block.session_key,
                &current_iv,
                &compressed,
            )?;
            let enc_size = encrypted_file_data.len() as u64;
            
            // Write encrypted file data
            self.output_file.write_all(&encrypted_file_data)?;
            self.current_position += enc_size;
            
            // Compute HMAC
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
            // Non-compression mode: stream read, encrypt, write
            let mut total_read = 0u64;
            let mut buffer = vec![0u8; BUFFER_SIZE];
            let mut all_encrypted_data = Vec::new(); // For HMAC computation
            
            loop {
                let bytes_read = input_file.read(&mut buffer)?;
                if bytes_read == 0 {
                    break;
                }
                
                total_read += bytes_read as u64;
                
                // Update progress
                if let Some(ref pb) = progress {
                    pb.set_position(total_read);
                }
                if let Some(ref cb) = callback {
                    let t = if total_for_callback > 0 { total_for_callback } else { original_size };
                    cb(total_read, t);
                }
                
                // For the last chunk, PKCS7 padding is needed
                let is_last_block = total_read >= original_size;
                
                if is_last_block {
                    // Last chunk: encrypt with padding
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
                    // Full chunk: encrypt without padding
                    let encrypted_chunk = aes_encrypt_no_padding(
                        &session_block.session_key,
                        &current_iv,
                        &buffer[..bytes_read],
                    )?;
                    
                    // Update IV to last 16 bytes of current ciphertext
                    current_iv = encrypted_chunk[encrypted_chunk.len()-16..].try_into().unwrap();
                    
                    self.output_file.write_all(&encrypted_chunk)?;
                    self.current_position += encrypted_chunk.len() as u64;
                    
                    if self.options.use_hmac {
                        all_encrypted_data.extend_from_slice(&encrypted_chunk);
                    }
                } else {
                    // Partial chunk (also the last chunk)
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
            
            // Calculate total encrypted size
            let encrypted_data_size = ((original_size as usize + 15) / 16) * 16;
            
            // Write HMAC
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

        // Record file info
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

    /// Build local header content (TLV format)
    fn build_local_header(&self, name: &str) -> Result<Vec<u8>> {
        let mut header = Vec::new();
        
        // FPAT - file path
        let name_bytes = name.as_bytes();
        header.extend_from_slice(b"FPAT");
        header.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        header.extend_from_slice(name_bytes);
        
        Ok(header)
    }

    /// Add directory (recursively add all files)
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

        // Add directory entry
        let dir_name = if base_name.is_empty() {
            path.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("folder")
                .to_string()
        } else {
            base_name.to_string()
        };

        self.add_directory(&format!("{}/", dir_name))?;

        // Recursively add child items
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

    /// Finish archive and write central directory and locator
    pub fn finish(mut self) -> Result<PathBuf> {
        // Record central directory start position
        let directory_start = self.current_position;

        // Generate session key block for directory encryption
        let key_size = self.master_key.len();
        let dir_session = SessionKeyBlock::generate(key_size, self.options.use_hmac);

        // Write encrypted session key block
        let encrypted_session = dir_session.encrypt(&self.master_key, self.options.use_hmac)?;
        self.output_file.write_all(&encrypted_session)?;
        self.current_position += encrypted_session.len() as u64;

        // Build central directory content (TLV format)
        let mut directory_content = Vec::new();
        for record in &self.file_records {
            // Build TLV content for single record
            let mut record_tlv = Vec::new();
            
            // FTYP - file type (1 byte)
            record_tlv.extend_from_slice(b"FTYP");
            record_tlv.push(if record.is_directory { 0x01 } else { 0x00 });
            
            // FSIZ - original size (8 bytes)
            record_tlv.extend_from_slice(b"FSIZ");
            record_tlv.extend_from_slice(&record.original_size.to_le_bytes());
            
            // FPAT - file path (2-byte length + path)
            let name_bytes = record.name.as_bytes();
            record_tlv.extend_from_slice(b"FPAT");
            record_tlv.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            record_tlv.extend_from_slice(name_bytes);
            
            // FLCT - local header position (8 bytes)
            record_tlv.extend_from_slice(b"FLCT");
            record_tlv.extend_from_slice(&record.local_header_pos.to_le_bytes());
            
            // FCSZ - compressed size (8 bytes, compression only)
            if record.compressed_size > 0 {
                record_tlv.extend_from_slice(b"FCSZ");
                record_tlv.extend_from_slice(&record.compressed_size.to_le_bytes());
            }
            
            // Write HDDR + record size + TLV content
            directory_content.extend_from_slice(TAG_DIRECTORY);
            directory_content.extend_from_slice(&(record_tlv.len() as u32).to_le_bytes());
            directory_content.extend_from_slice(&record_tlv);
        }

        // Record plaintext directory size (needed by decryptor)
        let directory_plaintext_size = directory_content.len() as u64;
        
        // Encrypt central directory
        let encrypted_directory = aes_encrypt(
            &dir_session.session_key,
            &dir_session.iv,
            &directory_content,
        )?;

        self.output_file.write_all(&encrypted_directory)?;
        self.current_position += encrypted_directory.len() as u64;

        // Compute directory HMAC (if enabled)
        if self.options.use_hmac {
            let hmac = compute_hmac(&dir_session.hmac_key, &encrypted_directory)?;
            self.output_file.write_all(&hmac)?;
            self.current_position += 32;
        }

        // Write locator (using plaintext directory size)
        self.write_locator(directory_start, directory_plaintext_size)?;

        Ok(self.output_path)
    }

    /// Write directory locator
    fn write_locator(&mut self, directory_pos: u64, directory_size: u64) -> Result<()> {
        let locator_start = self.current_position;

        // HLCT tag
        self.output_file.write_all(TAG_LOCATOR)?;

        // Version: DLVR + version
        self.output_file.write_all(TAG_VERSION)?;
        self.output_file.write_u32::<LittleEndian>(0x00000100)?; // v1.0

        // Location: DLCT + encrypted fields
        self.output_file.write_all(TAG_LOCATION)?;

        // Encrypt directory position and password verification fields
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

        // Hint: PSHN + length + content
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

    /// Build flags
    fn build_flags(&self) -> u32 {
        let mut flags = 0u32;

        // Bit 0: encrypt files
        flags |= FLAG_ENCRYPT_FILES;

        // Bit 1: encrypt directory
        flags |= FLAG_ENCRYPT_DIRECTORY;

        // Bit 2: file HMAC
        if self.options.use_hmac {
            flags |= FLAG_HMAC_FILES;
        }

        // Bit 3: directory HMAC
        if self.options.use_hmac {
            flags |= FLAG_HMAC_DIRECTORY;
        }

        // Bit 4: compression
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

/// Convenience function: encrypt single file or directory
pub fn encrypt_path<P: AsRef<Path>, Q: AsRef<Path>>(
    input: P,
    output: Q,
    password: &str,
    options: EncryptOptions,
    show_progress: bool,
) -> Result<PathBuf> {
    encrypt_path_with_callback(input, output, password, options, show_progress, None::<fn(u64, u64)>)
}

/// Encrypt with per-chunk progress callback.
/// Callback receives (bytes_read, total_bytes).
pub fn encrypt_path_with_callback<P: AsRef<Path>, Q: AsRef<Path>, F: Fn(u64, u64)>(
    input: P,
    output: Q,
    password: &str,
    options: EncryptOptions,
    show_progress: bool,
    callback: Option<F>,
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
        let total = input.metadata().map(|m| m.len()).unwrap_or(0);
        encryptor.add_single_file_with_callback(input, file_name, show_progress, total, &callback)?;
    }

    encryptor.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ArchiveDecryptor;
    use std::cell::RefCell;
    use std::io::Read;
    use tempfile::tempdir;

    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        // Create temp directory and test file
        let temp_dir = tempdir().unwrap();
        let test_file = temp_dir.path().join("test.txt");
        let crypto_file = temp_dir.path().join("test.crypto");
        let output_dir = temp_dir.path().join("output");

        // Large, compressible input exercises the streaming decompression path.
        let original = b"OpenCryptor streaming regression test\n".repeat(256 * 1024);
        std::fs::write(&test_file, &original).unwrap();
        std::fs::create_dir(&output_dir).unwrap();

        // Encrypt
        let options = EncryptOptions {
            key_bits: 128,
            hint: "test hint".to_string(),
            compress: true,
            use_hmac: true,
        };
        encrypt_path(&test_file, &crypto_file, "password123", options, false).unwrap();

        // Verify archive creation and streaming extraction.
        assert!(crypto_file.exists());

        let mut decryptor = ArchiveDecryptor::open(&crypto_file, "password123").unwrap();
        let entries = decryptor.list_files().unwrap();
        assert_eq!(entries.len(), 1);
        assert!(entries[0].compressed_size > 0);

        let progress = RefCell::new(Vec::new());
        let extracted = decryptor
            .extract_file_with_callback(&entries[0], &output_dir, |done, total| {
                progress.borrow_mut().push((done, total));
            })
            .unwrap();

        let mut actual = Vec::new();
        File::open(extracted)
            .unwrap()
            .read_to_end(&mut actual)
            .unwrap();
        assert_eq!(actual, original);

        let updates = progress.into_inner();
        assert!(!updates.is_empty());
        let (last_done, last_total) = updates.last().copied().unwrap();
        assert_eq!(last_done, last_total);
        assert!(updates.iter().all(|(done, total)| done <= total));
        assert!(updates.windows(2).all(|pair| pair[0].0 <= pair[1].0));
    }

    #[test]
    fn test_streaming_progress_is_monotonic_for_low_compression_data() {
        let temp_dir = tempdir().unwrap();
        let test_file = temp_dir.path().join("random.bin");
        let crypto_file = temp_dir.path().join("random.crypto");
        let output_dir = temp_dir.path().join("output");

        // Deterministic pseudo-random bytes produce a compressed stream larger
        // than the 1 MiB decrypt buffer, forcing decrypt/decompress interleave.
        let mut state = 0x4d59_5df4_d0f3_3173u64;
        let mut original = vec![0u8; 4 * 1024 * 1024 + 37];
        for byte in &mut original {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            *byte = state as u8;
        }
        std::fs::write(&test_file, &original).unwrap();
        std::fs::create_dir(&output_dir).unwrap();

        let options = EncryptOptions {
            key_bits: 128,
            hint: String::new(),
            compress: true,
            use_hmac: true,
        };
        encrypt_path(&test_file, &crypto_file, "progress-test", options, false).unwrap();

        let mut decryptor = ArchiveDecryptor::open(&crypto_file, "progress-test").unwrap();
        let entries = decryptor.list_files().unwrap();
        assert_eq!(entries.len(), 1);
        assert!(entries[0].compressed_size > 1024 * 1024);

        let progress = RefCell::new(Vec::new());
        let extracted = decryptor
            .extract_file_with_callback(&entries[0], &output_dir, |done, total| {
                progress.borrow_mut().push((done, total));
            })
            .unwrap();

        assert_eq!(std::fs::read(extracted).unwrap(), original);
        let updates = progress.into_inner();
        assert!(!updates.is_empty());
        assert!(updates.iter().all(|(done, total)| done <= total));
        assert!(updates.windows(2).all(|pair| pair[0].0 <= pair[1].0));
        assert_eq!(updates.last().copied(), Some((updates[0].1, updates[0].1)));
    }
}
