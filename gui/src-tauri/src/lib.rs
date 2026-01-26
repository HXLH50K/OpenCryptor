// OpenCryptor GUI - Tauri Backend

use open_cryptor::{read_hint, ArchiveDecryptor, CryptoError};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use tauri::{AppHandle, Emitter};

/// 文件信息返回结构
#[derive(Serialize)]
pub struct FileInfo {
    pub hint: String,
    pub aes_bits: u16,
    pub encrypt_directory: bool,
    pub encrypt_files: bool,
    pub hmac_directory: bool,
    pub hmac_files: bool,
}

/// 文件条目信息
#[derive(Serialize)]
pub struct FileEntryInfo {
    pub name: String,
    pub is_directory: bool,
    pub original_size: u64,
    pub compressed_size: u64,
}

/// 解密结果
#[derive(Serialize, Clone)]
pub struct DecryptResult {
    pub success: bool,
    pub files: Vec<String>,
    pub error: Option<String>,
}

/// 进度事件数据
#[derive(Clone, Serialize)]
pub struct ProgressPayload {
    pub current: u64,
    pub total: u64,
    pub filename: String,
    pub percent: f64,
}

/// 读取 .crypto 文件信息（无需密码）
#[tauri::command]
fn cmd_get_file_info(path: String) -> Result<FileInfo, String> {
    let (hint, locator) = read_hint(&path).map_err(|e| format!("{:?}", e))?;
    
    Ok(FileInfo {
        hint,
        aes_bits: locator.aes_key_bits(),
        encrypt_directory: locator.encrypt_directory(),
        encrypt_files: locator.encrypt_files(),
        hmac_directory: locator.hmac_directory(),
        hmac_files: locator.hmac_files(),
    })
}

/// 验证密码是否正确
#[tauri::command]
fn cmd_verify_password(path: String, password: String) -> Result<bool, String> {
    match ArchiveDecryptor::open(&path, &password) {
        Ok(_) => Ok(true),
        Err(CryptoError::InvalidPassword) => Ok(false),
        Err(e) => Err(format!("{:?}", e)),
    }
}

/// 列出文件内容
#[tauri::command]
fn cmd_list_files(path: String, password: String) -> Result<Vec<FileEntryInfo>, String> {
    let mut decryptor = ArchiveDecryptor::open(&path, &password)
        .map_err(|e| format!("{:?}", e))?;
    
    let entries = decryptor.list_files()
        .map_err(|e| format!("{:?}", e))?;
    
    Ok(entries.iter().map(|e| FileEntryInfo {
        name: e.name.clone(),
        is_directory: e.is_directory,
        original_size: e.original_size,
        compressed_size: e.compressed_size,
    }).collect())
}

/// 解密文件（异步版本，在后台线程执行）
#[tauri::command]
async fn cmd_decrypt_file(
    app: AppHandle,
    path: String,
    password: String,
    output_dir: String,
) -> Result<DecryptResult, String> {
    // 使用 spawn_blocking 在后台线程执行 CPU 密集型任务
    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut decryptor = match ArchiveDecryptor::open(&path, &password) {
            Ok(d) => d,
            Err(e) => return DecryptResult {
                success: false,
                files: vec![],
                error: Some(format!("{:?}", e)),
            },
        };
        
        // 获取总大小用于进度估算
        let total_size = decryptor.get_total_encrypted_size().unwrap_or(0);
        
        // 获取文件列表
        let entries = match decryptor.list_files() {
            Ok(e) => e,
            Err(e) => return DecryptResult {
                success: false,
                files: vec![],
                error: Some(format!("{:?}", e)),
            },
        };
        
        let output_path = PathBuf::from(&output_dir);
        let mut extracted_files = Vec::new();
        let mut processed: u64 = 0;
        
        // 逐个文件解密，发送进度
        for entry in &entries {
            // 发送进度
            let percent = if total_size > 0 {
                (processed as f64 / total_size as f64) * 100.0
            } else {
                0.0
            };
            
            let _ = app.emit("decrypt-progress", ProgressPayload {
                current: processed,
                total: total_size,
                filename: entry.name.clone(),
                percent,
            });
            
            // 解密文件
            match decryptor.extract_file_with_progress(&entry, &output_path, false) {
                Ok(path) => {
                    extracted_files.push(path.display().to_string());
                },
                Err(e) => {
                    return DecryptResult {
                        success: false,
                        files: extracted_files,
                        error: Some(format!("Error extracting {}: {:?}", entry.name, e)),
                    };
                }
            }
            
            processed += entry.encrypted_size;
        }
        
        // 发送完成进度
        let _ = app.emit("decrypt-progress", ProgressPayload {
            current: total_size,
            total: total_size,
            filename: "完成".to_string(),
            percent: 100.0,
        });
        
        DecryptResult {
            success: true,
            files: extracted_files,
            error: None,
        }
    }).await.map_err(|e| format!("Task error: {:?}", e))?;
    
    Ok(result)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            cmd_get_file_info,
            cmd_verify_password,
            cmd_list_files,
            cmd_decrypt_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
