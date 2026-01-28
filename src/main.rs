//! OpenCryptor CLI
//!
//! 兼容 MacPaw Encrypto .crypto 文件格式的加密解密工具
//! 加密输出使用 .ocrypto 扩展名

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use glob::glob;

use open_cryptor::{read_hint, ArchiveDecryptor, CryptoError, EncryptOptions, encrypt_path, Result};

// ============================================================================
// 退出码定义
// ============================================================================

const EXIT_SUCCESS: u8 = 0;
const EXIT_GENERAL_ERROR: u8 = 1;
const EXIT_INVALID_ARGS: u8 = 2;
const EXIT_FILE_NOT_FOUND: u8 = 3;
const EXIT_INVALID_FORMAT: u8 = 4;
const EXIT_IO_ERROR: u8 = 5;
const EXIT_DECRYPT_FAILED: u8 = 6;
const EXIT_PARTIAL_FAILURE: u8 = 7;

// ============================================================================
// CLI 定义
// ============================================================================

#[derive(Parser)]
#[command(name = "open-cryptor")]
#[command(author = "OpenCryptor Team")]
#[command(version = "0.2.0")]
#[command(about = "兼容 MacPaw Encrypto 的跨平台加密解密工具", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// 详细输出 (可叠加 -v, -vv, -vvv)
    #[arg(short, long, action = clap::ArgAction::Count, global = true)]
    verbose: u8,

    /// 静默模式，只输出错误
    #[arg(short, long, global = true)]
    quiet: bool,
}

#[derive(Clone, Copy, ValueEnum, Default)]
enum Algorithm {
    /// AES-128-CBC (默认, 兼容 Encrypto)
    #[default]
    Aes128,
    /// AES-192-CBC
    Aes192,
    /// AES-256-CBC
    Aes256,
}

impl std::fmt::Display for Algorithm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Algorithm::Aes128 => write!(f, "AES-128-CBC"),
            Algorithm::Aes192 => write!(f, "AES-192-CBC"),
            Algorithm::Aes256 => write!(f, "AES-256-CBC"),
        }
    }
}

#[derive(Subcommand)]
enum Commands {
    /// 解密 .crypto 或 .ocrypto 文件
    Decrypt {
        /// 输入文件或目录 (支持 glob 模式，如 "*.crypto")
        /// 如果指定目录，自动读取所有 .crypto 和 .ocrypto 文件
        #[arg(short, long, required = true)]
        input: String,

        /// 密码 (不推荐，密码会留在历史记录)
        #[arg(short, long)]
        password: Option<String>,

        /// 从文件读取密码 (暂未实现)
        #[arg(short = 'P', long)]
        password_file: Option<PathBuf>,

        /// 输出目录 (默认: 当前目录)
        #[arg(short, long, visible_alias = "O")]
        output: Option<PathBuf>,

        /// 解密成功后删除原文件
        #[arg(short, long)]
        delete: bool,

        /// 覆盖已存在的文件
        #[arg(short = 'f', long)]
        overwrite: bool,

        /// 跳过已存在的文件
        #[arg(short, long)]
        skip: bool,

        /// 遇到错误继续处理其他文件
        #[arg(short = 'c', long = "continue")]
        continue_on_error: bool,
    },

    /// 加密文件或文件夹
    Encrypt {
        /// 输入文件或文件夹 (单个路径，不支持通配符)
        #[arg(short, long, required = true)]
        input: PathBuf,

        /// 输出的 .ocrypto 文件路径
        #[arg(short, long, visible_alias = "O", required = true)]
        output: PathBuf,

        /// 密码
        #[arg(short, long)]
        password: Option<String>,

        /// 从文件读取密码 (暂未实现)
        #[arg(short = 'P', long)]
        password_file: Option<PathBuf>,

        /// 加密算法
        #[arg(short, long, value_enum, default_value_t = Algorithm::Aes128)]
        algorithm: Algorithm,

        /// 密码提示
        #[arg(short = 'H', long)]
        hint: Option<String>,

        /// 启用 zlib 压缩
        #[arg(short = 'z', long)]
        compress: bool,

        /// 加密成功后删除原文件/文件夹
        #[arg(short, long)]
        delete: bool,
    },

    /// 读取密码提示
    Hint {
        /// 输入文件 (支持 glob 模式)
        #[arg(short, long, required = true)]
        input: String,

        /// 输出到文件
        #[arg(short, long)]
        output: Option<PathBuf>,
    },

    /// 查看 .crypto/.ocrypto 文件信息 (无需密码)
    Info {
        /// 输入文件 (支持 glob 模式)
        #[arg(short, long, required = true)]
        input: String,
    },

    /// 列出 .crypto/.ocrypto 文件中的内容
    List {
        /// 输入文件
        #[arg(short, long, required = true)]
        input: PathBuf,

        /// 密码
        #[arg(short, long)]
        password: Option<String>,

        /// 从文件读取密码 (暂未实现)
        #[arg(short = 'P', long)]
        password_file: Option<PathBuf>,
    },

    /// 验证密码是否正确
    Verify {
        /// 输入文件 (支持 glob 模式)
        #[arg(short, long, required = true)]
        input: String,

        /// 密码
        #[arg(short, long)]
        password: Option<String>,

        /// 从文件读取密码 (暂未实现)
        #[arg(short = 'P', long)]
        password_file: Option<PathBuf>,
    },
}

// ============================================================================
// 入口点
// ============================================================================

fn main() -> ExitCode {
    let cli = Cli::parse();

    let result = match cli.command {
        Commands::Decrypt {
            input,
            password,
            password_file,
            output,
            delete,
            overwrite,
            skip,
            continue_on_error,
        } => cmd_decrypt(
            &input,
            password,
            password_file,
            output,
            delete,
            overwrite,
            skip,
            continue_on_error,
            cli.quiet,
        ),
        Commands::Encrypt {
            input,
            output,
            password,
            password_file,
            algorithm,
            hint,
            compress,
            delete,
        } => cmd_encrypt(
            &input,
            &output,
            password,
            password_file,
            algorithm,
            hint,
            compress,
            delete,
            cli.quiet,
        ),
        Commands::Hint { input, output } => cmd_hint(&input, output, cli.quiet),
        Commands::Info { input } => cmd_info(&input, cli.quiet),
        Commands::List {
            input,
            password,
            password_file,
        } => cmd_list(&input, password, password_file, cli.quiet),
        Commands::Verify {
            input,
            password,
            password_file,
        } => cmd_verify(&input, password, password_file, cli.quiet),
    };

    match result {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("❌ 错误: {}", e);
            ExitCode::from(error_to_exit_code(&e))
        }
    }
}

// ============================================================================
// 辅助函数
// ============================================================================

/// 将错误转换为退出码
fn error_to_exit_code(e: &CryptoError) -> u8 {
    match e {
        CryptoError::Io(_) => EXIT_IO_ERROR,
        CryptoError::InvalidPassword => EXIT_GENERAL_ERROR,
        CryptoError::InvalidMagicHeader => EXIT_INVALID_FORMAT,
        CryptoError::InvalidFormat(_) => EXIT_INVALID_FORMAT,
        CryptoError::InvalidLocator(_) => EXIT_INVALID_FORMAT,
        CryptoError::UnsupportedKeyLength(_) => EXIT_INVALID_FORMAT,
        CryptoError::DecryptionFailed => EXIT_DECRYPT_FAILED,
        CryptoError::DecompressionFailed(_) => EXIT_DECRYPT_FAILED,
        CryptoError::HmacVerificationFailed => EXIT_DECRYPT_FAILED,
        CryptoError::Utf8(_) => EXIT_GENERAL_ERROR,
        CryptoError::Other(_) => EXIT_GENERAL_ERROR,
        CryptoError::FileExists(_) => EXIT_GENERAL_ERROR,
    }
}

/// 展开 glob 模式
fn expand_input_pattern(pattern: &str) -> Result<Vec<PathBuf>> {
    // 检查是否是目录（以 / 或 \ 结尾，或是一个存在的目录）
    let path = PathBuf::from(pattern);
    if pattern.ends_with('/') || pattern.ends_with('\\') || (path.exists() && path.is_dir()) {
        // 目录模式：读取所有 .crypto 和 .ocrypto 文件
        let dir_path = if pattern.ends_with('/') || pattern.ends_with('\\') {
            pattern.to_string()
        } else {
            format!("{}/", pattern)
        };
        
        let mut all_paths = Vec::new();
        
        // 查找 .crypto 文件
        if let Ok(crypto_paths) = glob(&format!("{}*.crypto", dir_path)) {
            all_paths.extend(crypto_paths.filter_map(|r| r.ok()).filter(|p| p.is_file()));
        }
        
        // 查找 .ocrypto 文件
        if let Ok(ocrypto_paths) = glob(&format!("{}*.ocrypto", dir_path)) {
            all_paths.extend(ocrypto_paths.filter_map(|r| r.ok()).filter(|p| p.is_file()));
        }
        
        if all_paths.is_empty() {
            return Err(CryptoError::Other(format!(
                "目录中没有 .crypto 或 .ocrypto 文件: {}",
                pattern
            )));
        }
        
        return Ok(all_paths);
    }

    let paths: Vec<PathBuf> = glob(pattern)
        .map_err(|e| CryptoError::Other(format!("无效的模式: {}", e)))?
        .filter_map(|r: std::result::Result<PathBuf, glob::GlobError>| r.ok())
        .filter(|p: &PathBuf| p.is_file())
        .collect();

    if paths.is_empty() {
        // 尝试将其作为单个文件路径
        let path = PathBuf::from(pattern);
        if path.exists() && path.is_file() {
            return Ok(vec![path]);
        }
        return Err(CryptoError::Other(format!(
            "没有匹配的文件: {}",
            pattern
        )));
    }

    Ok(paths)
}

/// 获取密码（支持交互式输入）
fn get_password(
    password: Option<String>,
    password_file: Option<PathBuf>,
    prompt: &str,
) -> Result<String> {
    // 1. 命令行参数
    if let Some(p) = password {
        return Ok(p);
    }

    // 2. 密码文件 (暂未实现)
    if password_file.is_some() {
        return Err(CryptoError::Other(
            "-P/--password-file 暂未实现".to_string(),
        ));
    }

    // 3. 环境变量
    if let Ok(p) = std::env::var("OPEN_CRYPTOR_PASSWORD") {
        return Ok(p);
    }

    // 4. 交互式输入
    eprint!("{}", prompt);
    std::io::stderr().flush().ok();
    rpassword::read_password().map_err(|e| CryptoError::Io(e))
}

/// 删除源文件
fn delete_source_file(path: &PathBuf, quiet: bool) -> Result<()> {
    std::fs::remove_file(path)?;
    if !quiet {
        println!("🗑️  已删除: {}", path.display());
    }
    Ok(())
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

// ============================================================================
// 命令实现
// ============================================================================

/// decrypt 命令
fn cmd_decrypt(
    input: &str,
    password: Option<String>,
    password_file: Option<PathBuf>,
    output: Option<PathBuf>,
    delete: bool,
    overwrite: bool,
    skip: bool,
    continue_on_error: bool,
    quiet: bool,
) -> Result<u8> {
    let files = expand_input_pattern(input)?;
    let explicit_output = output.is_some();
    let base_output_dir = output.unwrap_or_else(|| std::env::current_dir().unwrap());

    // 获取密码
    let pwd = get_password(password, password_file, "密码: ")?;

    let mut success_count = 0;
    let mut fail_count = 0;

    for file in &files {
        if !quiet {
            println!("正在打开: {}", file.display());
        }

        let result = (|| -> Result<()> {
            let mut decryptor = ArchiveDecryptor::open(file, &pwd)?;
            if !quiet {
                println!("✅ 密码验证成功");
            }

            // 先获取文件列表，判断数量
            let entries = decryptor.list_files()?;
            let file_count = entries.iter().filter(|e| !e.is_directory).count();

            // 确定输出目录
            // 规则：
            // 1. 如果用户明确指定了 -o，使用用户指定的目录
            // 2. 如果只有1个文件，输出到当前目录 (./)
            // 3. 如果多于1个文件，输出到 ./<原文件名>/
            let output_dir = if explicit_output {
                base_output_dir.clone()
            } else if file_count <= 1 {
                base_output_dir.clone()
            } else {
                // 使用原文件名（不含 .crypto/.ocrypto 扩展名）作为输出目录
                let stem = file
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("output");
                base_output_dir.join(stem)
            };

            // 创建输出目录（如果不存在）
            if !output_dir.exists() {
                std::fs::create_dir_all(&output_dir)?;
            }

            if !quiet {
                println!("输出目录: {}\n", output_dir.display());
            }

            let extracted = decryptor.extract_all_with_options(&output_dir, !quiet, overwrite, skip)?;

            if !quiet {
                println!("\n✅ 解密完成! 共 {} 个文件", extracted.len());
                for path in &extracted {
                    println!("  - {}", path.display());
                }
            }

            // 删除原文件
            if delete {
                delete_source_file(file, quiet)?;
            }

            Ok(())
        })();

        match result {
            Ok(_) => success_count += 1,
            Err(e) => {
                fail_count += 1;
                eprintln!("❌ 处理 {} 失败: {}", file.display(), e);
                if !continue_on_error {
                    return Err(e);
                }
            }
        }
    }

    if fail_count > 0 && continue_on_error {
        if !quiet {
            println!(
                "\n⚠️  完成: {} 成功, {} 失败",
                success_count, fail_count
            );
        }
        return Ok(EXIT_PARTIAL_FAILURE);
    }

    Ok(EXIT_SUCCESS)
}

/// encrypt 命令
fn cmd_encrypt(
    input: &PathBuf,
    output: &PathBuf,
    password: Option<String>,
    password_file: Option<PathBuf>,
    algorithm: Algorithm,
    hint: Option<String>,
    compress: bool,
    delete: bool,
    quiet: bool,
) -> Result<u8> {
    // 检查输入路径是否存在
    if !input.exists() {
        return Err(CryptoError::Other(format!(
            "输入路径不存在: {}",
            input.display()
        )));
    }

    // 检查输出路径是否已存在
    if output.exists() {
        return Err(CryptoError::Other(format!(
            "输出文件已存在: {}",
            output.display()
        )));
    }

    // 获取密码（加密时需要输入两次确认）
    let pwd = get_password(password.clone(), password_file.clone(), "密码: ")?;

    // 如果是交互式输入，需要确认密码
    if password.is_none() && password_file.is_none() {
        let confirm = get_password(None, None, "确认密码: ")?;
        if pwd != confirm {
            return Err(CryptoError::Other("密码不匹配".to_string()));
        }
    }

    // 构建加密选项
    let key_bits = match algorithm {
        Algorithm::Aes128 => 128,
        Algorithm::Aes192 => 192,
        Algorithm::Aes256 => 256,
    };

    let options = EncryptOptions {
        key_bits,
        hint: hint.unwrap_or_default(),
        compress,
        use_hmac: true,
    };

    if !quiet {
        println!("输入: {}", input.display());
        println!("输出: {}", output.display());
        println!("算法: {}", algorithm);
        println!("压缩: {}", if compress { "是" } else { "否" });
        println!();
    }

    // 执行加密
    let result = encrypt_path(input, output, &pwd, options, !quiet)?;

    if !quiet {
        println!("\n✅ 加密完成!");
        println!("输出文件: {}", result.display());
    }

    // 删除原文件/目录
    if delete {
        if input.is_dir() {
            std::fs::remove_dir_all(input)?;
        } else {
            std::fs::remove_file(input)?;
        }
        if !quiet {
            println!("🗑️  已删除原文件: {}", input.display());
        }
    }

    Ok(EXIT_SUCCESS)
}

/// hint 命令
fn cmd_hint(input: &str, output: Option<PathBuf>, quiet: bool) -> Result<u8> {
    let files = expand_input_pattern(input)?;
    let mut lines = Vec::new();

    for file in &files {
        let (hint, _) = read_hint(file)?;
        let hint_display = if hint.is_empty() {
            "(无提示)".to_string()
        } else {
            hint
        };
        lines.push(format!("{}: {}", file.display(), hint_display));
    }

    if let Some(output_path) = output {
        std::fs::write(&output_path, lines.join("\n") + "\n")?;
        if !quiet {
            println!(
                "✅ 已将 {} 个文件的 hint 写入 {}",
                files.len(),
                output_path.display()
            );
        }
    } else {
        for line in &lines {
            println!("{}", line);
        }
    }

    Ok(EXIT_SUCCESS)
}

/// info 命令
fn cmd_info(input: &str, quiet: bool) -> Result<u8> {
    let files = expand_input_pattern(input)?;

    for file in &files {
        if !quiet && files.len() > 1 {
            println!("--- {} ---", file.display());
        }

        let (hint, locator) = read_hint(file)?;

        println!("{}", locator);

        if !hint.is_empty() {
            println!("\n💡 密码提示: \"{}\"", hint);
        }

        if files.len() > 1 {
            println!();
        }
    }

    Ok(EXIT_SUCCESS)
}

/// list 命令
fn cmd_list(
    input: &PathBuf,
    password: Option<String>,
    password_file: Option<PathBuf>,
    quiet: bool,
) -> Result<u8> {
    let pwd = get_password(password, password_file, "密码: ")?;

    if !quiet {
        println!("正在打开: {}", input.display());
    }

    let mut decryptor = ArchiveDecryptor::open(input, &pwd)?;
    if !quiet {
        println!("✅ 密码验证成功\n");
    }

    let entries = decryptor.list_files()?;

    println!("文件列表 ({} 个条目):", entries.len());
    println!(
        "{:<60} {:>15} {:>15}",
        "名称", "原始大小", "加密大小"
    );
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

    Ok(EXIT_SUCCESS)
}

/// verify 命令
fn cmd_verify(
    input: &str,
    password: Option<String>,
    password_file: Option<PathBuf>,
    quiet: bool,
) -> Result<u8> {
    let files = expand_input_pattern(input)?;
    let pwd = get_password(password, password_file, "密码: ")?;

    let mut all_correct = true;

    for file in &files {
        if !quiet {
            print!("验证 {}... ", file.display());
        }

        match ArchiveDecryptor::open(file, &pwd) {
            Ok(_) => {
                if !quiet {
                    println!("✅ 正确");
                }
            }
            Err(CryptoError::InvalidPassword) => {
                if !quiet {
                    println!("❌ 密码错误");
                }
                all_correct = false;
            }
            Err(e) => {
                if !quiet {
                    println!("❌ 错误: {}", e);
                }
                all_correct = false;
            }
        }
    }

    if all_correct {
        Ok(EXIT_SUCCESS)
    } else {
        Ok(EXIT_GENERAL_ERROR)
    }
}
