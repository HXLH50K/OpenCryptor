//! 加密模块
//! 
//! 包含 PBKDF2 密钥派生、AES-CBC 加解密、HMAC 验证

use aes::cipher::{BlockDecryptMut, KeyIvInit, block_padding::Pkcs7};
use hmac::Hmac;
use pbkdf2::pbkdf2_hmac;
use sha2::Sha256;

use crate::constants::*;
use crate::error::{CryptoError, Result};

type Aes128CbcDec = cbc::Decryptor<aes::Aes128>;
type Aes192CbcDec = cbc::Decryptor<aes::Aes192>;
type Aes256CbcDec = cbc::Decryptor<aes::Aes256>;
type HmacSha256 = Hmac<Sha256>;

/// 使用 PBKDF2-HMAC-SHA256 派生 Master Key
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

/// 使用 AES-CBC 解密数据 (Zero IV, No Padding)
///
/// 用于解密 Master Key 加密的数据 (如 Locator 中的字段)
pub fn aes_decrypt_zero_iv_no_padding(key: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>> {
    let iv = [0u8; 16];
    aes_decrypt_no_padding(key, &iv, ciphertext)
}

/// 使用 AES-CBC 解密数据 (带 PKCS7 padding)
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

/// 使用 AES-CBC 解密数据 (无 padding)
///
/// 原版 ENCryptor 在解密 Locator 字段和 Session Key Block 时使用无 padding 模式
pub fn aes_decrypt_no_padding(key: &[u8], iv: &[u8; 16], ciphertext: &[u8]) -> Result<Vec<u8>> {
    use aes::cipher::{BlockDecrypt, KeyInit};
    
    if ciphertext.len() % 16 != 0 {
        return Err(CryptoError::InvalidFormat(
            "Ciphertext length must be multiple of 16".to_string()
        ));
    }
    
    let mut result = Vec::with_capacity(ciphertext.len());
    let mut prev_block = *iv;
    
    match key.len() {
        16 => {
            let cipher = aes::Aes128::new_from_slice(key)
                .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
            
            for chunk in ciphertext.chunks(16) {
                let mut block = aes::Block::clone_from_slice(chunk);
                cipher.decrypt_block(&mut block);
                
                // CBC: XOR with previous ciphertext block
                for (i, byte) in block.iter_mut().enumerate() {
                    *byte ^= prev_block[i];
                }
                
                result.extend_from_slice(&block);
                prev_block.copy_from_slice(chunk);
            }
        }
        24 => {
            let cipher = aes::Aes192::new_from_slice(key)
                .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
            
            for chunk in ciphertext.chunks(16) {
                let mut block = aes::Block::clone_from_slice(chunk);
                cipher.decrypt_block(&mut block);
                
                for (i, byte) in block.iter_mut().enumerate() {
                    *byte ^= prev_block[i];
                }
                
                result.extend_from_slice(&block);
                prev_block.copy_from_slice(chunk);
            }
        }
        32 => {
            let cipher = aes::Aes256::new_from_slice(key)
                .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
            
            for chunk in ciphertext.chunks(16) {
                let mut block = aes::Block::clone_from_slice(chunk);
                cipher.decrypt_block(&mut block);
                
                for (i, byte) in block.iter_mut().enumerate() {
                    *byte ^= prev_block[i];
                }
                
                result.extend_from_slice(&block);
                prev_block.copy_from_slice(chunk);
            }
        }
        len => return Err(CryptoError::UnsupportedKeyLength(len as u8)),
    }
    
    Ok(result)
}

/// 验证密码是否正确 (当 encryptDirectory = YES)
///
/// 解密 32 字节: [directoryPosition, directorySize, reserved1, reserved2]
/// 然后验证 reserved1 XOR reserved2 == PASSWORD_CHECK_MAGIC
pub fn verify_password_with_directory(
    master_key: &[u8],
    dir_pos_encrypted: u64,
    dir_size_encrypted: u64,
    reserved1_encrypted: u64,
    reserved2_encrypted: u64,
) -> Result<(bool, u64, u64)> {
    // 合并为 32 字节密文块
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

/// 验证密码是否正确 (当 encryptDirectory = NO)
///
/// 只解密 16 字节: [reserved1, reserved2]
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

/// Session Key Block 结构
/// 
/// 包含用于加密文件数据的实际密钥和 IV
#[derive(Debug, Clone)]
pub struct SessionKeyBlock {
    /// HMAC Key (16 bytes)
    pub hmac_key: [u8; 16],
    /// IV for file data encryption (16 bytes)
    pub iv: [u8; 16],
    /// Session Key (长度取决于 AES 密钥长度)
    pub session_key: Vec<u8>,
}

impl SessionKeyBlock {
    /// 从加密的 Session Key Block 解密 (有 HMAC)
    ///
    /// 结构: [HMAC Key (16)] + [IV (16)] + [Session Key (keySize)]
    pub fn decrypt_with_hmac(master_key: &[u8], encrypted_block: &[u8]) -> Result<Self> {
        let decrypted = aes_decrypt_zero_iv_no_padding(master_key, encrypted_block)?;
        
        let expected_len = 16 + 16 + master_key.len(); // HMAC + IV + Key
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
    
    /// 从加密的 Session Key Block 解密 (无 HMAC)
    ///
    /// 结构: [IV (16)] + [Session Key (keySize)]
    pub fn decrypt_without_hmac(master_key: &[u8], encrypted_block: &[u8]) -> Result<Self> {
        let decrypted = aes_decrypt_zero_iv_no_padding(master_key, encrypted_block)?;
        
        let expected_len = 16 + master_key.len(); // IV + Key
        if decrypted.len() < expected_len {
            return Err(CryptoError::InvalidFormat(
                format!("Session key block too short: {} bytes, expected {}", decrypted.len(), expected_len)
            ));
        }
        
        let mut iv = [0u8; 16];
        iv.copy_from_slice(&decrypted[0..16]);
        let session_key = decrypted[16..16 + master_key.len()].to_vec();
        
        Ok(Self {
            hmac_key: [0u8; 16], // 无 HMAC 时不使用
            iv,
            session_key,
        })
    }
}

/// 使用 HMAC-SHA256 验证数据完整性
pub fn verify_hmac(key: &[u8], data: &[u8], expected_hmac: &[u8]) -> Result<bool> {
    use hmac::Mac;
    
    let mut mac = HmacSha256::new_from_slice(key)
        .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
    
    mac.update(data);
    
    Ok(mac.verify_slice(expected_hmac).is_ok())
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
