// Magic numbers (stored as-is in file, but when read as u32 little-endian they appear reversed)
// The file stores ASCII strings directly, so we compare as byte arrays
pub const MAGIC_HEADER: &[u8; 4] = b"MPE1";      // "MPE1" 文件头
pub const TAG_LOCAL_FILE: &[u8; 4] = b"HDLC";    // "HDLC" Local Header
pub const TAG_DIRECTORY: &[u8; 4] = b"HDDR";     // "HDDR" Directory Record
pub const TAG_LOCATOR: &[u8; 4] = b"HLCT";       // "HLCT" Locator
pub const TAG_LOCATOR_SIZE: &[u8; 4] = b"DLSZ";  // "DLSZ" Size Tag

// Field Tags
pub const TAG_VERSION: &[u8; 4] = b"DLVR";       // "DLVR" Version
pub const TAG_LOCATION: &[u8; 4] = b"DLCT";      // "DLCT" Directory Location
pub const TAG_SALT: &[u8; 4] = b"MSLT";          // "MSLT" Master Salt
pub const TAG_HINT: &[u8; 4] = b"PSHN";          // "PSHN" Password Hint
pub const TAG_FLAGS: &[u8; 4] = b"DFLG";         // "DFLG" Directory Flags

// Encryption constants
pub const PBKDF2_ITERATIONS: u32 = 4096;
pub const SALT_LENGTH: usize = 16;
pub const AES_BLOCK_SIZE: usize = 16;
pub const HMAC_LENGTH: usize = 32;

// Password verification magic
pub const PASSWORD_CHECK_MAGIC: u64 = 0x3145565245534552; // "RESERVE1"

// Flags
pub const FLAG_ENCRYPT_FILES: u32     = 0x01;   // Bit 0
pub const FLAG_ENCRYPT_DIRECTORY: u32 = 0x02;   // Bit 1
pub const FLAG_HMAC_FILES: u32        = 0x04;   // Bit 2
pub const FLAG_HMAC_DIRECTORY: u32    = 0x08;   // Bit 3
pub const FLAG_COMPRESS_FILES: u32    = 0x10;   // Bit 4

// AES key length in bits 8-15
pub const FLAG_AES_128: u32 = 0x0100;
pub const FLAG_AES_192: u32 = 0x0200;
pub const FLAG_AES_256: u32 = 0x0300;
