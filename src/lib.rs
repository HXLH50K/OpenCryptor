//! OpenCryptor 解密库
//!
//! 提供 MacPaw Encrypto .crypto 文件格式的解密功能

pub mod archive;
pub mod constants;
pub mod crypto;
pub mod error;
pub mod locator;

pub use archive::{ArchiveDecryptor, FileEntry, read_hint};
pub use error::{CryptoError, Result};
pub use locator::Locator;
