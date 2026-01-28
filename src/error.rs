use std::path::PathBuf;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum CryptoError {
    #[error("Invalid file format: {0}")]
    InvalidFormat(String),

    #[error("Invalid magic header: expected 'MPE1'")]
    InvalidMagicHeader,

    #[error("Invalid locator: {0}")]
    InvalidLocator(String),

    #[error("Invalid password")]
    InvalidPassword,

    #[error("Unsupported AES key length: {0}")]
    UnsupportedKeyLength(u8),

    #[error("Decryption failed")]
    DecryptionFailed,

    #[error("HMAC verification failed")]
    HmacVerificationFailed,

    #[error("Decompression failed: {0}")]
    DecompressionFailed(String),
    
    #[error("File already exists: {0}")]
    FileExists(PathBuf),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("UTF-8 decoding error: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),

    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, CryptoError>;
