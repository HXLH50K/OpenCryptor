//! Directory locator parsing module
//! 
//! Locator at end of .crypto file, contains:
//! - Salt (for key derivation)
//! - Password Hint
//! - Flags (encryption options)
//! - Directory position and size

use std::io::{Read, Seek, SeekFrom};
use byteorder::{LittleEndian, ReadBytesExt};

use crate::constants::*;
use crate::error::{CryptoError, Result};

/// Directory locator structure
#[derive(Debug, Clone)]
pub struct Locator {
    /// Version (usually 0x00000100 = v1.0)
    pub version: u32,
    /// Central directory offset in file
    pub directory_position: u64,
    /// Central directory size
    pub directory_size: u64,
    /// Password verification field 1 (encrypted)
    pub reserved1: u64,
    /// Password verification field 2 (encrypted)
    pub reserved2: u64,
    /// Feature flags
    pub flags: u32,
    /// Master Salt (16 bytes)
    pub salt: [u8; 16],
    /// Password hint
    pub hint: String,
}

impl Locator {
    /// Read locator from file
    pub fn from_reader<R: Read + Seek>(reader: &mut R) -> Result<Self> {
        // 1. Read locator size from end of file
        reader.seek(SeekFrom::End(-8))?;
        
        let mut size_tag = [0u8; 4];
        reader.read_exact(&mut size_tag)?;
        
        if &size_tag != TAG_LOCATOR_SIZE {
            return Err(CryptoError::InvalidLocator(
                format!("Expected 'DLSZ' tag, got {:?}", size_tag)
            ));
        }
        
        let locator_size = reader.read_u32::<LittleEndian>()? as i64;
        
        // 2. Seek to locator start
        reader.seek(SeekFrom::End(-locator_size))?;
        
        // 3. Validate HLCT tag
        let mut locator_tag = [0u8; 4];
        reader.read_exact(&mut locator_tag)?;
        
        if &locator_tag != TAG_LOCATOR {
            return Err(CryptoError::InvalidLocator(
                format!("Expected 'HLCT' tag, got {:?}", locator_tag)
            ));
        }
        
        // 4. Parse fields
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
        
        // Read up to -8 position (before DLSZ)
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
                    // Unknown tag, skip
                }
            }
            
            current_pos = reader.stream_position()?;
        }
        
        Ok(locator)
    }
    
    /// Get AES key length (bits)
    pub fn aes_key_bits(&self) -> u16 {
        match (self.flags >> 8) & 0xFF {
            0x01 => 128,
            0x02 => 192,
            0x03 => 256,
            _ => 128, // Default AES-128
        }
    }
    
    /// Whether file encryption is enabled
    pub fn encrypt_files(&self) -> bool {
        self.flags & FLAG_ENCRYPT_FILES != 0
    }
    
    /// Whether directory encryption is enabled
    pub fn encrypt_directory(&self) -> bool {
        self.flags & FLAG_ENCRYPT_DIRECTORY != 0
    }
    
    /// Whether file HMAC is enabled
    pub fn hmac_files(&self) -> bool {
        self.flags & FLAG_HMAC_FILES != 0
    }
    
    /// Whether directory HMAC is enabled
    pub fn hmac_directory(&self) -> bool {
        self.flags & FLAG_HMAC_DIRECTORY != 0
    }
    
    /// Whether compression is enabled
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
        writeln!(f, "  - File HMAC: {}", self.hmac_files())?;
        writeln!(f, "  - Directory HMAC: {}", self.hmac_directory())?;
        writeln!(f, "  - Compress: {}", self.compress_files())?;
        writeln!(f, "Salt: {:02X?}", self.salt)?;
        writeln!(f, "Hint: \"{}\"", self.hint)?;
        Ok(())
    }
}
