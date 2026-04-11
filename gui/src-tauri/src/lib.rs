// OpenCryptor GUI - Tauri Backend

use open_cryptor::{read_hint, ArchiveDecryptor, CryptoError, EncryptOptions, encrypt_path_with_callback};
use serde::Serialize;
use std::path::PathBuf;
use std::time::Instant;
use tauri::{AppHandle, Emitter};

#[derive(Serialize)]
pub struct FileInfo {
    pub hint: String,
    pub aes_bits: u16,
    pub encrypt_directory: bool,
    pub encrypt_files: bool,
    pub hmac_directory: bool,
    pub hmac_files: bool,
    pub is_valid_crypto: bool,
}

#[derive(Serialize)]
pub struct FileEntryInfo {
    pub name: String,
    pub is_directory: bool,
    pub original_size: u64,
    pub compressed_size: u64,
}

#[derive(Serialize, Clone)]
pub struct OpResult {
    pub success: bool,
    pub files: Vec<String>,
    pub error: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct ProgressPayload {
    pub current: u64,
    pub total: u64,
    pub filename: String,
    pub percent: f64,
}

/// Try reading .crypto info. Returns is_valid_crypto=false for non-crypto files.
#[tauri::command]
fn cmd_get_file_info(path: String) -> Result<FileInfo, String> {
    match read_hint(&path) {
        Ok((hint, locator)) => Ok(FileInfo {
            hint,
            aes_bits: locator.aes_key_bits(),
            encrypt_directory: locator.encrypt_directory(),
            encrypt_files: locator.encrypt_files(),
            hmac_directory: locator.hmac_directory(),
            hmac_files: locator.hmac_files(),
            is_valid_crypto: true,
        }),
        Err(_) => Ok(FileInfo {
            hint: String::new(),
            aes_bits: 0,
            encrypt_directory: false,
            encrypt_files: false,
            hmac_directory: false,
            hmac_files: false,
            is_valid_crypto: false,
        }),
    }
}

#[tauri::command]
fn cmd_verify_password(path: String, password: String) -> Result<bool, String> {
    match ArchiveDecryptor::open(&path, &password) {
        Ok(_) => Ok(true),
        Err(CryptoError::InvalidPassword) => Ok(false),
        Err(e) => Err(format!("{:?}", e)),
    }
}

#[tauri::command]
fn cmd_list_files(path: String, password: String) -> Result<Vec<FileEntryInfo>, String> {
    let mut decryptor = ArchiveDecryptor::open(&path, &password)
        .map_err(|e| format!("{:?}", e))?;
    let entries = decryptor.list_files().map_err(|e| format!("{:?}", e))?;
    Ok(entries.iter().map(|e| FileEntryInfo {
        name: e.name.clone(),
        is_directory: e.is_directory,
        original_size: e.original_size,
        compressed_size: e.compressed_size,
    }).collect())
}

#[tauri::command]
async fn cmd_decrypt_file(
    app: AppHandle,
    path: String,
    password: String,
    output_dir: String,
) -> Result<OpResult, String> {
    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut decryptor = match ArchiveDecryptor::open(&path, &password) {
            Ok(d) => d,
            Err(e) => return OpResult { success: false, files: vec![], error: Some(format!("{:?}", e)) },
        };
        let total_size = decryptor.get_total_encrypted_size().unwrap_or(0);
        let entries = match decryptor.list_files() {
            Ok(e) => e,
            Err(e) => return OpResult { success: false, files: vec![], error: Some(format!("{:?}", e)) },
        };

        let output_path = PathBuf::from(&output_dir);
        let mut extracted = Vec::new();
        let mut processed: u64 = 0;
        let n = entries.len().max(1) as f64;

        let t0 = Instant::now();
        for (i, entry) in entries.iter().enumerate() {
            let entry_name = entry.name.clone();
            let app_ref = &app;

            match decryptor.extract_file_with_callback(&entry, &output_path, |done, total| {
                // Per-chunk progress: combine file-level offset with intra-file progress
                let file_done = done as f64;
                let file_total = total.max(1) as f64;
                let intra = file_done / file_total;
                let overall = if total_size > 0 {
                    ((processed as f64 + entry.encrypted_size as f64 * intra) / total_size as f64) * 100.0
                } else {
                    (i as f64 + intra) / n * 100.0
                };
                let _ = app_ref.emit("progress", ProgressPayload {
                    current: processed + (entry.encrypted_size as f64 * intra) as u64,
                    total: total_size,
                    filename: entry_name.clone(),
                    percent: overall.min(99.9),
                });
            }) {
                Ok(p) => extracted.push(p.display().to_string()),
                Err(e) => return OpResult { success: false, files: extracted, error: Some(format!("{}: {:?}", entry.name, e)) },
            }
            processed += entry.encrypted_size;
        }

        let _ = app.emit("progress", ProgressPayload {
            current: total_size, total: total_size,
            filename: format!("Done in {:.1}s", t0.elapsed().as_secs_f64()), percent: 100.0,
        });
        OpResult { success: true, files: extracted, error: None }
    }).await.map_err(|e| format!("Task error: {:?}", e))?;
    Ok(result)
}

#[tauri::command]
async fn cmd_encrypt_file(
    app: AppHandle,
    input_path: String,
    output_path: String,
    password: String,
    hint: String,
    compress: bool,
) -> Result<OpResult, String> {
    let result = tauri::async_runtime::spawn_blocking(move || {
        let _ = app.emit("progress", ProgressPayload { current: 0, total: 100, filename: "Encrypting...".into(), percent: 0.0 });
        std::thread::sleep(std::time::Duration::from_millis(5));

        let opts = EncryptOptions { key_bits: 128, hint, compress, use_hmac: true };
        let t0 = Instant::now();
        let app_ref = &app;
        match encrypt_path_with_callback(&input_path, &output_path, &password, opts, false, Some(|done: u64, total: u64| {
            let pct = if total > 0 { done as f64 / total as f64 * 100.0 } else { 0.0 };
            let _ = app_ref.emit("progress", ProgressPayload {
                current: done, total, filename: "Encrypting...".into(), percent: pct.min(99.9),
            });
        })) {
            Ok(p) => {
                let _ = app.emit("progress", ProgressPayload {
                    current: 100, total: 100,
                    filename: format!("Done in {:.1}s", t0.elapsed().as_secs_f64()), percent: 100.0,
                });
                OpResult { success: true, files: vec![p.display().to_string()], error: None }
            }
            Err(e) => OpResult { success: false, files: vec![], error: Some(format!("{:?}", e)) },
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
            cmd_encrypt_file,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
