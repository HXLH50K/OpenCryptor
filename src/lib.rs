//! OpenCryptor 加密解密库
//!
//! 提供 MacPaw Encrypto .crypto 文件格式的加密解密功能

pub mod archive;
pub mod constants;
pub mod crypto;
pub mod encryptor;
pub mod error;
pub mod locator;

pub use archive::{ArchiveDecryptor, FileEntry, read_hint};
pub use encryptor::{ArchiveEncryptor, EncryptOptions, encrypt_path};
pub use error::{CryptoError, Result};
pub use locator::Locator;
