//! Crypto module
//!
//! Contains PBKDF2 key derivation, AES-CBC encryption/decryption, HMAC verification

use aes::cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit, block_padding::Pkcs7};
use hmac::{Hmac, Mac};
use pbkdf2::pbkdf2_hmac;
use rand::Rng;
use sha2::Sha256;

use crate::constants::*;
use crate::error::{CryptoError, Result};

type Aes128CbcDec = cbc::Decryptor<aes::Aes128>;
type Aes192CbcDec = cbc::Decryptor<aes::Aes192>;
type Aes256CbcDec = cbc::Decryptor<aes::Aes256>;
type Aes128CbcEnc = cbc::Encryptor<aes::Aes128>;
type Aes192CbcEnc = cbc::Encryptor<aes::Aes192>;
type Aes256CbcEnc = cbc::Encryptor<aes::Aes256>;
type HmacSha256 = Hmac<Sha256>;

/// Derive master key using PBKDF2-HMAC-SHA256 Master Key
pub fn derive_master_key(password: &str, salt: &[u8; 16], key_bits: u16) -> Vec<u8> {
    let key_len = (key_bits / 8) as usize;
    let mut key = vec![0u8; key_len];
    
    pbkdf2_hmac::<Sha256>(
        password.as_bytes(),
        salt,
        PBKDF2_ITERATIONS,
        &mut key,
    );
    
    key
}

/// AES-CBC decryption (Zero IV, No Padding)
///
/// Used to decrypt data encrypted with master key (e.g., locator fields)
pub fn aes_decrypt_zero_iv_no_padding(key: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>> {
    let iv = [0u8; 16];
    aes_decrypt_no_padding(key, &iv, ciphertext)
}

/// AES-CBC decryption (with PKCS7 padding)
pub fn aes_decrypt(key: &[u8], iv: &[u8; 16], ciphertext: &[u8]) -> Result<Vec<u8>> {
    let mut buffer = ciphertext.to_vec();
    
    match key.len() {
        16 => {
            let decryptor = Aes128CbcDec::new_from_slices(key, iv)
                .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
            let result = decryptor
                .decrypt_padded_mut::<Pkcs7>(&mut buffer)
                .map_err(|_| CryptoError::InvalidPassword)?;
            Ok(result.to_vec())
        }
        24 => {
            let decryptor = Aes192CbcDec::new_from_slices(key, iv)
                .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
            let result = decryptor
                .decrypt_padded_mut::<Pkcs7>(&mut buffer)
                .map_err(|_| CryptoError::InvalidPassword)?;
            Ok(result.to_vec())
        }
        32 => {
            let decryptor = Aes256CbcDec::new_from_slices(key, iv)
                .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
            let result = decryptor
                .decrypt_padded_mut::<Pkcs7>(&mut buffer)
                .map_err(|_| CryptoError::InvalidPassword)?;
            Ok(result.to_vec())
        }
        len => Err(CryptoError::UnsupportedKeyLength(len as u8)),
    }
}

/// AES-CBC decryption (no padding)
///
/// Original ENCryptor uses no-padding mode when decrypting locator fields and session key blocks
pub fn aes_decrypt_no_padding(key: &[u8], iv: &[u8; 16], ciphertext: &[u8]) -> Result<Vec<u8>> {
    let mut buffer = ciphertext.to_vec();
    aes_decrypt_no_padding_inplace(key, iv, &mut buffer)?;
    Ok(buffer)
}

/// AES-CBC in-place decryption (no padding, zero-copy)
///
/// Decrypts directly in buffer, avoiding memory allocation
pub fn aes_decrypt_no_padding_inplace(key: &[u8], iv: &[u8; 16], buffer: &mut [u8]) -> Result<()> {
    use aes::cipher::block_padding::NoPadding;
    
    if buffer.len() % 16 != 0 {
        return Err(CryptoError::InvalidFormat(
            "Buffer length must be a multiple of 16".to_string()
        ));
    }
    
    match key.len() {
        16 => {
            let decryptor = Aes128CbcDec::new_from_slices(key, iv)
                .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
            decryptor.decrypt_padded_mut::<NoPadding>(buffer)
                .map_err(|_| CryptoError::DecryptionFailed)?;
        }
        24 => {
            let decryptor = Aes192CbcDec::new_from_slices(key, iv)
                .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
            decryptor.decrypt_padded_mut::<NoPadding>(buffer)
                .map_err(|_| CryptoError::DecryptionFailed)?;
        }
        32 => {
            let decryptor = Aes256CbcDec::new_from_slices(key, iv)
                .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
            decryptor.decrypt_padded_mut::<NoPadding>(buffer)
                .map_err(|_| CryptoError::DecryptionFailed)?;
        }
        len => return Err(CryptoError::UnsupportedKeyLength(len as u8)),
    }
    
    Ok(())
}

/// Verify password (when encryptDirectory = YES)
///
/// Decrypt 32 bytes: [directoryPosition, directorySize, reserved1, reserved2]
/// Then verify reserved1 XOR reserved2 == PASSWORD_CHECK_MAGIC
pub fn verify_password_with_directory(
    master_key: &[u8],
    dir_pos_encrypted: u64,
    dir_size_encrypted: u64,
    reserved1_encrypted: u64,
    reserved2_encrypted: u64,
) -> Result<(bool, u64, u64)> {
    // Combine into 32-byte ciphertext block
    let mut ciphertext = [0u8; 32];
    ciphertext[0..8].copy_from_slice(&dir_pos_encrypted.to_le_bytes());
    ciphertext[8..16].copy_from_slice(&dir_size_encrypted.to_le_bytes());
    ciphertext[16..24].copy_from_slice(&reserved1_encrypted.to_le_bytes());
    ciphertext[24..32].copy_from_slice(&reserved2_encrypted.to_le_bytes());
    
    let decrypted = aes_decrypt_zero_iv_no_padding(master_key, &ciphertext)?;
    
    if decrypted.len() < 32 {
        return Ok((false, 0, 0));
    }
    
    let dir_pos = u64::from_le_bytes(decrypted[0..8].try_into().unwrap());
    let dir_size = u64::from_le_bytes(decrypted[8..16].try_into().unwrap());
    let r1 = u64::from_le_bytes(decrypted[16..24].try_into().unwrap());
    let r2 = u64::from_le_bytes(decrypted[24..32].try_into().unwrap());
    
    let is_valid = (r1 ^ r2) == PASSWORD_CHECK_MAGIC;
    
    Ok((is_valid, dir_pos, dir_size))
}

/// Verify password (when encryptDirectory = NO)
///
/// Only decrypt 16 bytes: [reserved1, reserved2]
pub fn verify_password_without_directory(
    master_key: &[u8],
    reserved1_encrypted: u64,
    reserved2_encrypted: u64,
) -> Result<bool> {
    let mut ciphertext = [0u8; 16];
    ciphertext[0..8].copy_from_slice(&reserved1_encrypted.to_le_bytes());
    ciphertext[8..16].copy_from_slice(&reserved2_encrypted.to_le_bytes());
    
    let decrypted = aes_decrypt_zero_iv_no_padding(master_key, &ciphertext)?;
    
    if decrypted.len() < 16 {
        return Ok(false);
    }
    
    let r1 = u64::from_le_bytes(decrypted[0..8].try_into().unwrap());
    let r2 = u64::from_le_bytes(decrypted[8..16].try_into().unwrap());
    
    Ok((r1 ^ r2) == PASSWORD_CHECK_MAGIC)
}

/// Session key block structure
/// 
/// Contains the actual key and IV used for file data encryption
#[derive(Debug, Clone)]
pub struct SessionKeyBlock {
    /// HMAC key (16 bytes)
    pub hmac_key: [u8; 16],
    /// IV for file data encryption (16 bytes)
    pub iv: [u8; 16],
    /// Session key (length depends on AES key length)
    pub session_key: Vec<u8>,
}

impl SessionKeyBlock {
    /// Decrypt from encrypted session key block (with HMAC)
    ///
    /// Structure: [HMAC key (16)] + [IV (16)] + [session key (key_len)]
    pub fn decrypt_with_hmac(master_key: &[u8], encrypted_block: &[u8]) -> Result<Self> {
        let decrypted = aes_decrypt_zero_iv_no_padding(master_key, encrypted_block)?;
        
        let expected_len = 16 + 16 + master_key.len(); // HMAC key + IV + session key
        if decrypted.len() < expected_len {
            return Err(CryptoError::InvalidFormat(
                format!("Session key block too short: {} bytes, expected {}", decrypted.len(), expected_len)
            ));
        }
        
        let mut hmac_key = [0u8; 16];
        let mut iv = [0u8; 16];
        
        hmac_key.copy_from_slice(&decrypted[0..16]);
        iv.copy_from_slice(&decrypted[16..32]);
        let session_key = decrypted[32..32 + master_key.len()].to_vec();
        
        Ok(Self {
            hmac_key,
            iv,
            session_key,
        })
    }
    
    /// Decrypt from encrypted session key block (without HMAC)
    ///
    /// Structure: [IV (16)] + [session key (key_len)]
    pub fn decrypt_without_hmac(master_key: &[u8], encrypted_block: &[u8]) -> Result<Self> {
        let decrypted = aes_decrypt_zero_iv_no_padding(master_key, encrypted_block)?;
        
        let expected_len = 16 + master_key.len(); // IV + session key
        if decrypted.len() < expected_len {
            return Err(CryptoError::InvalidFormat(
                format!("Session key block too short: {} bytes, expected {}", decrypted.len(), expected_len)
            ));
        }
        
        let mut iv = [0u8; 16];
        iv.copy_from_slice(&decrypted[0..16]);
        let session_key = decrypted[16..16 + master_key.len()].to_vec();
        
        Ok(Self {
            hmac_key: [0u8; 16], // Not used when HMAC is disabled
            iv,
            session_key,
        })
    }
}

/// Verify data integrity using HMAC-SHA256
pub fn verify_hmac(key: &[u8], data: &[u8], expected_hmac: &[u8]) -> Result<bool> {
    let mut mac = HmacSha256::new_from_slice(key)
        .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
    
    mac.update(data);
    
    Ok(mac.verify_slice(expected_hmac).is_ok())
}

/// Compute HMAC-SHA256
pub fn compute_hmac(key: &[u8], data: &[u8]) -> Result<[u8; 32]> {
    let mut mac = HmacSha256::new_from_slice(key)
        .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
    
    mac.update(data);
    
    let result = mac.finalize();
    let mut output = [0u8; 32];
    output.copy_from_slice(&result.into_bytes());
    Ok(output)
}

/// Generate random salt
pub fn generate_salt() -> [u8; 16] {
    rand::thread_rng().gen()
}

/// Generate random IV
pub fn generate_iv() -> [u8; 16] {
    rand::thread_rng().gen()
}

/// AES-CBC encryption (with PKCS7 padding)
pub fn aes_encrypt(key: &[u8], iv: &[u8; 16], plaintext: &[u8]) -> Result<Vec<u8>> {
    use aes::cipher::block_padding::Pkcs7;
    
    // Calculate required buffer size (including padding)
    let block_size = 16;
    let padded_len = ((plaintext.len() / block_size) + 1) * block_size;
    let mut buffer = vec![0u8; padded_len];
    buffer[..plaintext.len()].copy_from_slice(plaintext);
    
    match key.len() {
        16 => {
            let encryptor = Aes128CbcEnc::new_from_slices(key, iv)
                .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
            let result = encryptor
                .encrypt_padded_mut::<Pkcs7>(&mut buffer, plaintext.len())
                .map_err(|_| CryptoError::Other("Encryption failed".to_string()))?;
            Ok(result.to_vec())
        }
        24 => {
            let encryptor = Aes192CbcEnc::new_from_slices(key, iv)
                .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
            let result = encryptor
                .encrypt_padded_mut::<Pkcs7>(&mut buffer, plaintext.len())
                .map_err(|_| CryptoError::Other("Encryption failed".to_string()))?;
            Ok(result.to_vec())
        }
        32 => {
            let encryptor = Aes256CbcEnc::new_from_slices(key, iv)
                .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
            let result = encryptor
                .encrypt_padded_mut::<Pkcs7>(&mut buffer, plaintext.len())
                .map_err(|_| CryptoError::Other("Encryption failed".to_string()))?;
            Ok(result.to_vec())
        }
        len => Err(CryptoError::UnsupportedKeyLength(len as u8)),
    }
}

/// AES-CBC encryption (no padding, requires data length to be a multiple of 16)
pub fn aes_encrypt_no_padding(key: &[u8], iv: &[u8; 16], plaintext: &[u8]) -> Result<Vec<u8>> {
    use aes::cipher::block_padding::NoPadding;
    
    if plaintext.len() % 16 != 0 {
        return Err(CryptoError::InvalidFormat(
            "Plaintext length must be a multiple of 16".to_string()
        ));
    }
    
    let mut buffer = plaintext.to_vec();
    
    match key.len() {
        16 => {
            let encryptor = Aes128CbcEnc::new_from_slices(key, iv)
                .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
            encryptor
                .encrypt_padded_mut::<NoPadding>(&mut buffer, plaintext.len())
                .map_err(|_| CryptoError::Other("Encryption failed".to_string()))?;
        }
        24 => {
            let encryptor = Aes192CbcEnc::new_from_slices(key, iv)
                .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
            encryptor
                .encrypt_padded_mut::<NoPadding>(&mut buffer, plaintext.len())
                .map_err(|_| CryptoError::Other("Encryption failed".to_string()))?;
        }
        32 => {
            let encryptor = Aes256CbcEnc::new_from_slices(key, iv)
                .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
            encryptor
                .encrypt_padded_mut::<NoPadding>(&mut buffer, plaintext.len())
                .map_err(|_| CryptoError::Other("Encryption failed".to_string()))?;
        }
        len => return Err(CryptoError::UnsupportedKeyLength(len as u8)),
    }
    
    Ok(buffer)
}

/// AES-CBC encryption (zero IV, no padding)
pub fn aes_encrypt_zero_iv_no_padding(key: &[u8], plaintext: &[u8]) -> Result<Vec<u8>> {
    let iv = [0u8; 16];
    aes_encrypt_no_padding(key, &iv, plaintext)
}

impl SessionKeyBlock {
    /// Generate new session key block (for encryption)
    pub fn generate(key_size: usize, use_hmac: bool) -> Self {
        let mut rng = rand::thread_rng();
        
        let hmac_key: [u8; 16] = if use_hmac {
            rng.gen()
        } else {
            [0u8; 16]
        };
        
        let iv: [u8; 16] = rng.gen();
        let mut session_key = vec![0u8; key_size];
        rng.fill(&mut session_key[..]);
        
        Self {
            hmac_key,
            iv,
            session_key,
        }
    }
    
    /// Encrypt session key block
    pub fn encrypt(&self, master_key: &[u8], use_hmac: bool) -> Result<Vec<u8>> {
        // Build plaintext block: [HMAC key (16)] + [IV (16)] + [session key]
        let mut plaintext = Vec::new();
        
        if use_hmac {
            plaintext.extend_from_slice(&self.hmac_key);
        }
        plaintext.extend_from_slice(&self.iv);
        plaintext.extend_from_slice(&self.session_key);
        
        // Pad to 16-byte alignment
        let padding_needed = (16 - (plaintext.len() % 16)) % 16;
        if padding_needed > 0 {
            plaintext.resize(plaintext.len() + padding_needed, 0);
        }
        
        // Encrypt with zero IV
        aes_encrypt_zero_iv_no_padding(master_key, &plaintext)
    }
}

/// Generate password verification fields
///
/// Returns (encrypted_reserved1, encrypted_reserved2)
/// Verify after decryption: (r1 ^ r2) == PASSWORD_CHECK_MAGIC
pub fn generate_password_check_fields(master_key: &[u8], encrypt_directory: bool) -> Result<(u64, u64, u64, u64)> {
    let mut rng = rand::thread_rng();
    let seed: u64 = rng.gen();
    let reserved1 = PASSWORD_CHECK_MAGIC ^ seed;
    let reserved2 = seed;
    
    if encrypt_directory {
        // Placeholder：Directory position and size will be filled in later during encryption
        // Returns unencrypted values here; actual values are encrypted when written
        Ok((0, 0, reserved1, reserved2))
    } else {
        // Only encrypt reserved1 and reserved2
        let mut plaintext = [0u8; 16];
        plaintext[0..8].copy_from_slice(&reserved1.to_le_bytes());
        plaintext[8..16].copy_from_slice(&reserved2.to_le_bytes());
        
        let encrypted = aes_encrypt_zero_iv_no_padding(master_key, &plaintext)?;
        
        let enc_r1 = u64::from_le_bytes(encrypted[0..8].try_into().unwrap());
        let enc_r2 = u64::from_le_bytes(encrypted[8..16].try_into().unwrap());
        
        Ok((0, 0, enc_r1, enc_r2))
    }
}

/// Encrypt directory location info and password verification fields
///
/// Encrypt 32 bytes: [dir_pos, dir_size, reserved1, reserved2]
pub fn encrypt_directory_location(
    master_key: &[u8],
    dir_pos: u64,
    dir_size: u64,
) -> Result<(u64, u64, u64, u64)> {
    let mut rng = rand::thread_rng();
    let seed: u64 = rng.gen();
    let reserved1 = PASSWORD_CHECK_MAGIC ^ seed;
    let reserved2 = seed;
    
    let mut plaintext = [0u8; 32];
    plaintext[0..8].copy_from_slice(&dir_pos.to_le_bytes());
    plaintext[8..16].copy_from_slice(&dir_size.to_le_bytes());
    plaintext[16..24].copy_from_slice(&reserved1.to_le_bytes());
    plaintext[24..32].copy_from_slice(&reserved2.to_le_bytes());
    
    let encrypted = aes_encrypt_zero_iv_no_padding(master_key, &plaintext)?;
    
    let enc_pos = u64::from_le_bytes(encrypted[0..8].try_into().unwrap());
    let enc_size = u64::from_le_bytes(encrypted[8..16].try_into().unwrap());
    let enc_r1 = u64::from_le_bytes(encrypted[16..24].try_into().unwrap());
    let enc_r2 = u64::from_le_bytes(encrypted[24..32].try_into().unwrap());
    
    Ok((enc_pos, enc_size, enc_r1, enc_r2))
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_derive_master_key() {
        let password = "test123";
        let salt = [0u8; 16];
        
        let key = derive_master_key(password, &salt, 128);
        assert_eq!(key.len(), 16);
        
        let key = derive_master_key(password, &salt, 256);
        assert_eq!(key.len(), 32);
    }
}
