//! 加密模块
//!
//! 包含 PBKDF2 密钥派生、AES-CBC 加解密、HMAC 验证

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
    let mut buffer = ciphertext.to_vec();
    aes_decrypt_no_padding_inplace(key, iv, &mut buffer)?;
    Ok(buffer)
}

/// 使用 AES-CBC 原地解密数据 (无 padding, 零拷贝)
///
/// 直接在缓冲区中解密，避免内存分配
pub fn aes_decrypt_no_padding_inplace(key: &[u8], iv: &[u8; 16], buffer: &mut [u8]) -> Result<()> {
    use aes::cipher::block_padding::NoPadding;
    
    if buffer.len() % 16 != 0 {
        return Err(CryptoError::InvalidFormat(
            "Buffer length must be multiple of 16".to_string()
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
    let mut mac = HmacSha256::new_from_slice(key)
        .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
    
    mac.update(data);
    
    Ok(mac.verify_slice(expected_hmac).is_ok())
}

/// 计算 HMAC-SHA256
pub fn compute_hmac(key: &[u8], data: &[u8]) -> Result<[u8; 32]> {
    let mut mac = HmacSha256::new_from_slice(key)
        .map_err(|e| CryptoError::InvalidFormat(e.to_string()))?;
    
    mac.update(data);
    
    let result = mac.finalize();
    let mut output = [0u8; 32];
    output.copy_from_slice(&result.into_bytes());
    Ok(output)
}

/// 生成随机 Salt
pub fn generate_salt() -> [u8; 16] {
    rand::thread_rng().gen()
}

/// 生成随机 IV
pub fn generate_iv() -> [u8; 16] {
    rand::thread_rng().gen()
}

/// 使用 AES-CBC 加密数据 (带 PKCS7 padding)
pub fn aes_encrypt(key: &[u8], iv: &[u8; 16], plaintext: &[u8]) -> Result<Vec<u8>> {
    use aes::cipher::block_padding::Pkcs7;
    
    // 计算需要的缓冲区大小 (包含 padding)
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

/// 使用 AES-CBC 加密数据 (无 padding，要求数据长度是 16 的倍数)
pub fn aes_encrypt_no_padding(key: &[u8], iv: &[u8; 16], plaintext: &[u8]) -> Result<Vec<u8>> {
    use aes::cipher::block_padding::NoPadding;
    
    if plaintext.len() % 16 != 0 {
        return Err(CryptoError::InvalidFormat(
            "Plaintext length must be multiple of 16".to_string()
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

/// 使用 AES-CBC 加密数据 (Zero IV, 无 padding)
pub fn aes_encrypt_zero_iv_no_padding(key: &[u8], plaintext: &[u8]) -> Result<Vec<u8>> {
    let iv = [0u8; 16];
    aes_encrypt_no_padding(key, &iv, plaintext)
}

impl SessionKeyBlock {
    /// 生成新的 Session Key Block (用于加密)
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
    
    /// 加密 Session Key Block
    pub fn encrypt(&self, master_key: &[u8], use_hmac: bool) -> Result<Vec<u8>> {
        // 构建明文块: [HMAC Key (16)] + [IV (16)] + [Session Key]
        let mut plaintext = Vec::new();
        
        if use_hmac {
            plaintext.extend_from_slice(&self.hmac_key);
        }
        plaintext.extend_from_slice(&self.iv);
        plaintext.extend_from_slice(&self.session_key);
        
        // Pad to 16-byte boundary
        let padding_needed = (16 - (plaintext.len() % 16)) % 16;
        if padding_needed > 0 {
            plaintext.resize(plaintext.len() + padding_needed, 0);
        }
        
        // 使用 Zero IV 加密
        aes_encrypt_zero_iv_no_padding(master_key, &plaintext)
    }
}

/// 生成密码验证字段
///
/// 返回 (encrypted_reserved1, encrypted_reserved2)
/// 解密后验证: (r1 ^ r2) == PASSWORD_CHECK_MAGIC
pub fn generate_password_check_fields(master_key: &[u8], encrypt_directory: bool) -> Result<(u64, u64, u64, u64)> {
    let mut rng = rand::thread_rng();
    let seed: u64 = rng.gen();
    let reserved1 = PASSWORD_CHECK_MAGIC ^ seed;
    let reserved2 = seed;
    
    if encrypt_directory {
        // 占位符：加密时目录位置和大小需要后续填入
        // 这里返回未加密的值，实际写入时需要加密
        Ok((0, 0, reserved1, reserved2))
    } else {
        // 只加密 reserved1 和 reserved2
        let mut plaintext = [0u8; 16];
        plaintext[0..8].copy_from_slice(&reserved1.to_le_bytes());
        plaintext[8..16].copy_from_slice(&reserved2.to_le_bytes());
        
        let encrypted = aes_encrypt_zero_iv_no_padding(master_key, &plaintext)?;
        
        let enc_r1 = u64::from_le_bytes(encrypted[0..8].try_into().unwrap());
        let enc_r2 = u64::from_le_bytes(encrypted[8..16].try_into().unwrap());
        
        Ok((0, 0, enc_r1, enc_r2))
    }
}

/// 加密目录位置信息和密码验证字段
///
/// 加密 32 字节: [dir_pos, dir_size, reserved1, reserved2]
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
