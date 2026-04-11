// OpenCryptor GUI - Tauri Backend

use open_cryptor::{read_hint, ArchiveDecryptor, CryptoError};
use serde::Serialize;
use std::path::PathBuf;
use std::time::Instant;
use tauri::{AppHandle, Emitter};

/// File info response structure
#[derive(Serialize)]
pub struct FileInfo {
    pub hint: String,
    pub aes_bits: u16,
    pub encrypt_directory: bool,
    pub encrypt_files: bool,
    pub hmac_directory: bool,
    pub hmac_files: bool,
}

/// File entry info
#[derive(Serialize)]
pub struct FileEntryInfo {
    pub name: String,
    pub is_directory: bool,
    pub original_size: u64,
    pub compressed_size: u64,
}

/// Decryption result
#[derive(Serialize, Clone)]
pub struct DecryptResult {
    pub success: bool,
    pub files: Vec<String>,
    pub error: Option<String>,
}

/// Progress event data
#[derive(Clone, Serialize)]
pub struct ProgressPayload {
    pub current: u64,
    pub total: u64,
    pub filename: String,
    pub percent: f64,
}

/// Read .crypto file info (no password needed)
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

/// Verify password correctness
#[tauri::command]
fn cmd_verify_password(path: String, password: String) -> Result<bool, String> {
    match ArchiveDecryptor::open(&path, &password) {
        Ok(_) => Ok(true),
        Err(CryptoError::InvalidPassword) => Ok(false),
        Err(e) => Err(format!("{:?}", e)),
    }
}

/// List file contents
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

/// Decrypt file (async, runs in background thread)
#[tauri::command]
async fn cmd_decrypt_file(
    app: AppHandle,
    path: String,
    password: String,
    output_dir: String,
) -> Result<DecryptResult, String> {
    // Use spawn_blocking to run CPU-intensive task in background thread
    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut decryptor = match ArchiveDecryptor::open(&path, &password) {
            Ok(d) => d,
            Err(e) => return DecryptResult {
                success: false,
                files: vec![],
                error: Some(format!("{:?}", e)),
            },
        };
        
        // Get total size for progress estimation
        let total_size = decryptor.get_total_encrypted_size().unwrap_or(0);
        
        // Get file list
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
        
        // Decrypt files one by one, sending progress
        let start_time = Instant::now();
        for (file_idx, entry) in entries.iter().enumerate() {
            // Send pre-file progress
            let percent = if total_size > 0 {
                (processed as f64 / total_size as f64) * 100.0
            } else {
                (file_idx as f64 / entries.len() as f64) * 100.0
            };
            
            let _ = app.emit("decrypt-progress", ProgressPayload {
                current: processed,
                total: total_size,
                filename: entry.name.clone(),
                percent,
            });
            
            // Decrypt file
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
            
            // Send post-file progress
            let updated_percent = if total_size > 0 {
                (processed as f64 / total_size as f64) * 100.0
            } else {
                ((file_idx + 1) as f64 / entries.len() as f64) * 100.0
            };
            let _ = app.emit("decrypt-progress", ProgressPayload {
                current: processed,
                total: total_size,
                filename: entry.name.clone(),
                percent: updated_percent,
            });
        }
        
        let elapsed = start_time.elapsed();
        let _ = app.emit("decrypt-progress", ProgressPayload {
            current: total_size,
            total: total_size,
            filename: format!("Done in {:.1}s", elapsed.as_secs_f64()),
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
