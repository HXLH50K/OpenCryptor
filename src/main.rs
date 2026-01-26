//! OpenCryptor CLI
//!
//! 兼容 MacPaw Encrypto .crypto 文件格式的解密工具

mod archive;
mod constants;
mod crypto;
mod error;
mod locator;

use std::path::PathBuf;

use clap::{Parser, Subcommand};

use crate::archive::{read_hint, ArchiveDecryptor};
use crate::error::Result;

#[derive(Parser)]
#[command(name = "open-cryptor")]
#[command(author = "OpenCryptor Team")]
#[command(version = "0.1.0")]
#[command(about = "兼容 MacPaw Encrypto 的跨平台解密工具", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// 查看 .crypto 文件信息 (无需密码)
    Info {
        /// .crypto 文件路径
        #[arg(value_name = "FILE")]
        file: PathBuf,
    },
    
    /// 解密 .crypto 文件
    Decrypt {
        /// .crypto 文件路径
        #[arg(value_name = "FILE")]
        file: PathBuf,
        
        /// 密码
        #[arg(short, long)]
        password: String,
        
        /// 输出目录 (默认: 当前目录)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    
    /// 列出 .crypto 文件中的内容
    List {
        /// .crypto 文件路径
        #[arg(value_name = "FILE")]
        file: PathBuf,
        
        /// 密码
        #[arg(short, long)]
        password: String,
    },
    
    /// 验证密码是否正确
    Verify {
        /// .crypto 文件路径
        #[arg(value_name = "FILE")]
        file: PathBuf,
        
        /// 密码
        #[arg(short, long)]
        password: String,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    
    match cli.command {
        Commands::Info { file } => cmd_info(&file),
        Commands::Decrypt { file, password, output } => cmd_decrypt(&file, &password, output),
        Commands::List { file, password } => cmd_list(&file, &password),
        Commands::Verify { file, password } => cmd_verify(&file, &password),
    }
}

/// 显示文件信息
fn cmd_info(file: &PathBuf) -> Result<()> {
    println!("读取文件: {}", file.display());
    
    let (hint, locator) = read_hint(file)?;
    
    println!("\n{}", locator);
    
    if !hint.is_empty() {
        println!("\n💡 密码提示: \"{}\"", hint);
    }
    
    Ok(())
}

/// 解密文件
fn cmd_decrypt(file: &PathBuf, password: &str, output: Option<PathBuf>) -> Result<()> {
    println!("正在打开: {}", file.display());
    
    let mut decryptor = ArchiveDecryptor::open(file, password)?;
    println!("✅ 密码验证成功");
    
    let output_dir = output.unwrap_or_else(|| std::env::current_dir().unwrap());
    println!("输出目录: {}\n", output_dir.display());
    
    // 使用带进度显示的解密
    let extracted = decryptor.extract_all_with_progress(&output_dir, true)?;
    
    println!("\n✅ 解密完成! 共 {} 个文件:", extracted.len());
    for path in &extracted {
        println!("  - {}", path.display());
    }
    
    Ok(())
}

/// 列出文件内容
fn cmd_list(file: &PathBuf, password: &str) -> Result<()> {
    println!("正在打开: {}", file.display());
    
    let mut decryptor = ArchiveDecryptor::open(file, password)?;
    println!("✅ 密码验证成功\n");
    
    let entries = decryptor.list_files()?;
    
    println!("文件列表 ({} 个条目):", entries.len());
    println!("{:<60} {:>15} {:>15}", "名称", "原始大小", "加密大小");
    println!("{}", "-".repeat(92));
    
    for entry in &entries {
        let type_indicator = if entry.is_directory { "📁" } else { "📄" };
        println!(
            "{} {:<58} {:>15} {:>15}",
            type_indicator,
            entry.name,
            format_size(entry.original_size),
            format_size(entry.encrypted_size)
        );
    }
    
    Ok(())
}

/// 验证密码
fn cmd_verify(file: &PathBuf, password: &str) -> Result<()> {
    println!("正在验证: {}", file.display());
    
    match ArchiveDecryptor::open(file, password) {
        Ok(_) => {
            println!("✅ 密码正确!");
            Ok(())
        }
        Err(crate::error::CryptoError::InvalidPassword) => {
            println!("❌ 密码错误!");
            Ok(())
        }
        Err(e) => Err(e),
    }
}

/// 格式化文件大小
fn format_size(size: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    
    if size >= GB {
        format!("{:.2} GB", size as f64 / GB as f64)
    } else if size >= MB {
        format!("{:.2} MB", size as f64 / MB as f64)
    } else if size >= KB {
        format!("{:.2} KB", size as f64 / KB as f64)
    } else {
        format!("{} B", size)
    }
}

