//! OpenCryptor encryption/decryption library
//!
//! Provides encryption and decryption for MacPaw Encrypto .crypto file format

pub mod archive;
pub mod constants;
pub mod crypto;
pub mod encryptor;
pub mod error;
pub mod locator;

pub use archive::{ArchiveDecryptor, FileEntry, read_hint};
pub use encryptor::{ArchiveEncryptor, EncryptOptions, encrypt_path, encrypt_path_with_callback};
pub use error::{CryptoError, Result};
pub use locator::Locator;
