//! OpenCryptor CLI
//!
//! Encryption/decryption tool compatible with MacPaw Encrypto .crypto file format
//! Encrypted output uses .ocrypto extension

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use glob::glob;

use open_cryptor::{read_hint, ArchiveDecryptor, CryptoError, EncryptOptions, encrypt_path, Result};

// ============================================================================
// Exit codes
// ============================================================================

const EXIT_SUCCESS: u8 = 0;
const EXIT_GENERAL_ERROR: u8 = 1;
const _EXIT_INVALID_ARGS: u8 = 2;
const _EXIT_FILE_NOT_FOUND: u8 = 3;
const EXIT_INVALID_FORMAT: u8 = 4;
const EXIT_IO_ERROR: u8 = 5;
const EXIT_DECRYPT_FAILED: u8 = 6;
const EXIT_PARTIAL_FAILURE: u8 = 7;

// ============================================================================
// CLI definitions
// ============================================================================

#[derive(Parser)]
#[command(name = "open-cryptor")]
#[command(author = "OpenCryptor Team")]
#[command(version = env!("CARGO_PKG_VERSION"))]
#[command(about = "Cross-platform encryption/decryption tool compatible with MacPaw Encrypto\nAliases: ocrypt, op | GUI: open-cryptor-gui, ocryptg, opg", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Input file (without subcommand: with -p auto-decrypt, without -p show info)
    #[arg(global = false)]
    input: Option<String>,

    /// Password (without subcommand: if provided decrypt, otherwise show info)
    #[arg(short, long, global = false)]
    password: Option<String>,

    /// Output directory (used in no-subcommand + decrypt mode)
    #[arg(short, long, global = false)]
    output: Option<PathBuf>,

    /// Verbose output (stackable -v, -vv, -vvv)
    #[arg(short, long, action = clap::ArgAction::Count, global = true)]
    verbose: u8,

    /// Quiet mode, only show errors
    #[arg(short, long, global = true)]
    quiet: bool,
}

#[derive(Clone, Copy, ValueEnum, Default)]
enum Algorithm {
    /// AES-128-CBC (default, Encrypto compatible)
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
    /// Decrypt .crypto or .ocrypto files
    #[command(visible_alias = "d")]
    Decrypt {
        /// Input file or directory (supports glob patterns, e.g. "*.crypto")
        /// If a directory is specified, reads all .crypto and .ocrypto files
        #[arg(value_name = "INPUT")]
        input: String,

        /// Password (not recommended, visible in shell history)
        #[arg(short, long)]
        password: Option<String>,

        /// Read password from file
        #[arg(short = 'P', long)]
        password_file: Option<PathBuf>,

        /// Output directory (default: current directory)
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Delete source file after successful decryption
        #[arg(short, long)]
        delete: bool,

        /// Overwrite existing files
        #[arg(short = 'f', long)]
        overwrite: bool,

        /// Skip existing files
        #[arg(short, long)]
        skip: bool,

        /// Continue processing other files on error
        #[arg(short = 'c', long = "continue")]
        continue_on_error: bool,
    },

    /// Encrypt file or folder
    #[command(visible_alias = "e")]
    Encrypt {
        /// Input file or folder (single path, no wildcards)
        #[arg(value_name = "INPUT")]
        input: PathBuf,

        /// Output .ocrypto file path
        #[arg(short, long, required = true)]
        output: PathBuf,

        /// Password
        #[arg(short, long)]
        password: Option<String>,

        /// Read password from file
        #[arg(short = 'P', long)]
        password_file: Option<PathBuf>,

        /// Encryption algorithm
        #[arg(short, long, value_enum, default_value_t = Algorithm::Aes128)]
        algorithm: Algorithm,

        /// Password hint
        #[arg(short = 'H', long)]
        hint: Option<String>,

        /// Enable zlib compression
        #[arg(short = 'z', long)]
        compress: bool,

        /// Delete source file/folder after successful encryption
        #[arg(short, long)]
        delete: bool,
    },

    /// Read password hint
    #[command(visible_alias = "h")]
    Hint {
        /// Input file (supports glob patterns)
        #[arg(value_name = "INPUT")]
        input: String,

        /// Output to file
        #[arg(short, long)]
        output: Option<PathBuf>,
    },

    /// View .crypto/.ocrypto file info (no password needed)
    #[command(visible_alias = "i")]
    Info {
        /// Input file (supports glob patterns)
        #[arg(value_name = "INPUT")]
        input: String,
    },

    /// List contents of .crypto/.ocrypto file
    #[command(visible_alias = "ls")]
    List {
        /// Input file
        #[arg(value_name = "INPUT")]
        input: PathBuf,

        /// Password
        #[arg(short, long)]
        password: Option<String>,

        /// Read password from file
        #[arg(short = 'P', long)]
        password_file: Option<PathBuf>,
    },

    /// Verify password correctness
    #[command(visible_alias = "v")]
    Verify {
        /// Input file (supports glob patterns)
        #[arg(value_name = "INPUT")]
        input: String,

        /// Password
        #[arg(short, long)]
        password: Option<String>,

        /// Read password from file
        #[arg(short = 'P', long)]
        password_file: Option<PathBuf>,
    },
}

// ============================================================================
// Entry point
// ============================================================================

fn main() -> ExitCode {
    let cli = Cli::parse();

    let result = match cli.command {
        Some(Commands::Decrypt {
            input,
            password,
            password_file,
            output,
            delete,
            overwrite,
            skip,
            continue_on_error,
        }) => cmd_decrypt(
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
        Some(Commands::Encrypt {
            input,
            output,
            password,
            password_file,
            algorithm,
            hint,
            compress,
            delete,
        }) => cmd_encrypt(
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
        Some(Commands::Hint { input, output }) => cmd_hint(&input, output, cli.quiet),
        Some(Commands::Info { input }) => cmd_info(&input, cli.quiet),
        Some(Commands::List {
            input,
            password,
            password_file,
        }) => cmd_list(&input, password, password_file, cli.quiet),
        Some(Commands::Verify {
            input,
            password,
            password_file,
        }) => cmd_verify(&input, password, password_file, cli.quiet),
        None => {
            // Smart detect mode: infer action from arguments when no subcommand given
            match cli.input {
                Some(input) => {
                    if cli.password.is_some() {
                        // Has password -> decrypt
                        cmd_decrypt(
                            &input,
                            cli.password,
                            None,
                            cli.output,
                            false,
                            false,
                            false,
                            false,
                            cli.quiet,
                        )
                    } else if cli.output.is_some() {
                        // No password but has -o -> user may want decrypt but forgot password
                        Err(CryptoError::Other(
                            "Decryption requires a password, use -p to provide one".to_string(),
                        ))
                    } else {
                        // No password, no output -> show file info
                        cmd_info(&input, cli.quiet)
                    }
                }
                None => {
                    // No input -> show help
                    use clap::CommandFactory;
                    Cli::command().print_help().ok();
                    println!();
                    Ok(EXIT_SUCCESS)
                }
            }
        }
    };

    match result {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("Error: {}", e);
            ExitCode::from(error_to_exit_code(&e))
        }
    }
}

// ============================================================================
// Helper functions
// ============================================================================

/// Convert error to exit code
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

/// Expand glob pattern
fn expand_input_pattern(pattern: &str) -> Result<Vec<PathBuf>> {
    // Check if directory (ends with / or \, or is an existing directory)
    let path = PathBuf::from(pattern);
    if pattern.ends_with('/') || pattern.ends_with('\\') || (path.exists() && path.is_dir()) {
        // Directory mode: read all .crypto and .ocrypto files
        let dir_path = if pattern.ends_with('/') || pattern.ends_with('\\') {
            pattern.to_string()
        } else {
            format!("{}/", pattern)
        };
        
        let mut all_paths = Vec::new();
        
        // Find .crypto files
        if let Ok(crypto_paths) = glob(&format!("{}*.crypto", dir_path)) {
            all_paths.extend(crypto_paths.filter_map(|r| r.ok()).filter(|p| p.is_file()));
        }
        
        // Find .ocrypto files
        if let Ok(ocrypto_paths) = glob(&format!("{}*.ocrypto", dir_path)) {
            all_paths.extend(ocrypto_paths.filter_map(|r| r.ok()).filter(|p| p.is_file()));
        }
        
        if all_paths.is_empty() {
            return Err(CryptoError::Other(format!(
                "No .crypto or .ocrypto files in directory: {}",
                pattern
            )));
        }
        
        return Ok(all_paths);
    }

    let paths: Vec<PathBuf> = glob(pattern)
        .map_err(|e| CryptoError::Other(format!("Invalid pattern: {}", e)))?
        .filter_map(|r: std::result::Result<PathBuf, glob::GlobError>| r.ok())
        .filter(|p: &PathBuf| p.is_file())
        .collect();

    if paths.is_empty() {
        // Try as single file path
        let path = PathBuf::from(pattern);
        if path.exists() && path.is_file() {
            return Ok(vec![path]);
        }
        return Err(CryptoError::Other(format!(
            "No matching files: {}",
            pattern
        )));
    }

    Ok(paths)
}

/// Get password (supports interactive input)
fn get_password(
    password: Option<String>,
    password_file: Option<PathBuf>,
    prompt: &str,
) -> Result<String> {
    // 1. Command line argument
    if let Some(p) = password {
        return Ok(p);
    }

    // 2. Password file
    if let Some(ref pf) = password_file {
        let content = std::fs::read_to_string(pf)
            .map_err(|e| CryptoError::Other(format!("Cannot read password file {}: {}", pf.display(), e)))?;
        let trimmed = content.trim_end_matches(&['\n', '\r'][..]);
        if trimmed.is_empty() {
            return Err(CryptoError::Other(format!("Password file is empty: {}", pf.display())));
        }
        return Ok(trimmed.to_string());
    }

    // 3. Environment variable
    if let Ok(p) = std::env::var("OPEN_CRYPTOR_PASSWORD") {
        return Ok(p);
    }

    // 4. Interactive input
    eprint!("{}", prompt);
    std::io::stderr().flush().ok();
    rpassword::read_password().map_err(|e| CryptoError::Io(e))
}

/// Delete source file
fn delete_source_file(path: &PathBuf, quiet: bool) -> Result<()> {
    std::fs::remove_file(path)?;
    if !quiet {
        println!("Deleted: {}", path.display());
    }
    Ok(())
}

/// Format file size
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
// Command implementations
// ============================================================================

/// decrypt command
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

    // Get password
    let pwd = get_password(password, password_file, "Password: ")?;

    let mut success_count = 0;
    let mut fail_count = 0;

    for file in &files {
        if !quiet {
            println!("Opening: {}", file.display());
        }

        let result = (|| -> Result<()> {
            let mut decryptor = ArchiveDecryptor::open(file, &pwd)?;
            if !quiet {
                println!("Password verified");
            }

            // Get file list first to determine count
            let entries = decryptor.list_files()?;
            let file_count = entries.iter().filter(|e| !e.is_directory).count();

            // Determine output directory
            // Rules:
            // 1. If user specified -o, use that directory
            // 2. If only 1 file, output to current directory (./) 
            // 3. If more than 1 file, output to ./<original_filename>/
            let output_dir = if explicit_output {
                base_output_dir.clone()
            } else if file_count <= 1 {
                base_output_dir.clone()
            } else {
                // Use original filename (without .crypto/.ocrypto extension) as output directory
                let stem = file
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("output");
                base_output_dir.join(stem)
            };

            // Create output directory if it does not exist
            if !output_dir.exists() {
                std::fs::create_dir_all(&output_dir)?;
            }

            if !quiet {
                println!("Output directory: {}\n", output_dir.display());
            }

            let extracted = decryptor.extract_all_with_options(&output_dir, !quiet, overwrite, skip)?;

            if !quiet {
                println!("\nDecryption complete! {} file(s)", extracted.len());
                for path in &extracted {
                    println!("  - {}", path.display());
                }
            }

            // Delete source file
            if delete {
                delete_source_file(file, quiet)?;
            }

            Ok(())
        })();

        match result {
            Ok(_) => success_count += 1,
            Err(e) => {
                fail_count += 1;
                eprintln!("Failed to process {}: {}", file.display(), e);
                if !continue_on_error {
                    return Err(e);
                }
            }
        }
    }

    if fail_count > 0 && continue_on_error {
        if !quiet {
            println!(
                "\nDone: {} succeeded, {} failed",
                success_count, fail_count
            );
        }
        return Ok(EXIT_PARTIAL_FAILURE);
    }

    Ok(EXIT_SUCCESS)
}

/// encrypt command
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
    // Check if input path exists
    if !input.exists() {
        return Err(CryptoError::Other(format!(
            "Input path does not exist: {}",
            input.display()
        )));
    }

    // Check if output path already exists
    if output.exists() {
        return Err(CryptoError::Other(format!(
            "Output file already exists: {}",
            output.display()
        )));
    }

    // Get password (encryption requires double confirmation)
    let pwd = get_password(password.clone(), password_file.clone(), "Password: ")?;

    // If interactive input, require password confirmation
    if password.is_none() && password_file.is_none() {
        let confirm = get_password(None, None, "Confirm password: ")?;
        if pwd != confirm {
            return Err(CryptoError::Other("Passwords do not match".to_string()));
        }
    }

    // Build encryption options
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
        println!("Input: {}", input.display());
        println!("Output: {}", output.display());
        println!("Algorithm: {}", algorithm);
        println!("Compression: {}", if compress { "Yes" } else { "No" });
        println!();
    }

    // Execute encryption
    let result = encrypt_path(input, output, &pwd, options, !quiet)?;

    if !quiet {
        println!("\nEncryption complete!");
        println!("Output file: {}", result.display());
    }

    // Delete source file/directory
    if delete {
        if input.is_dir() {
            std::fs::remove_dir_all(input)?;
        } else {
            std::fs::remove_file(input)?;
        }
        if !quiet {
            println!("Deleted source: {}", input.display());
        }
    }

    Ok(EXIT_SUCCESS)
}

/// hint command
fn cmd_hint(input: &str, output: Option<PathBuf>, quiet: bool) -> Result<u8> {
    let files = expand_input_pattern(input)?;
    let mut lines = Vec::new();

    for file in &files {
        let (hint, _) = read_hint(file)?;
        let hint_display = if hint.is_empty() {
            "(no hint)".to_string()
        } else {
            hint
        };
        lines.push(format!("{}: {}", file.display(), hint_display));
    }

    if let Some(output_path) = output {
        std::fs::write(&output_path, lines.join("\n") + "\n")?;
        if !quiet {
            println!(
                "Wrote hints from {} file(s) to {}",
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

/// info command
fn cmd_info(input: &str, quiet: bool) -> Result<u8> {
    let files = expand_input_pattern(input)?;

    for file in &files {
        if !quiet && files.len() > 1 {
            println!("--- {} ---", file.display());
        }

        let (hint, locator) = read_hint(file)?;

        println!("{}", locator);

        if !hint.is_empty() {
            println!("\nHint: \"{}\"", hint);
        }

        if files.len() > 1 {
            println!();
        }
    }

    Ok(EXIT_SUCCESS)
}

/// list command
fn cmd_list(
    input: &PathBuf,
    password: Option<String>,
    password_file: Option<PathBuf>,
    quiet: bool,
) -> Result<u8> {
    let pwd = get_password(password, password_file, "Password: ")?;

    if !quiet {
        println!("Opening: {}", input.display());
    }

    let mut decryptor = ArchiveDecryptor::open(input, &pwd)?;
    if !quiet {
        println!("Password verified\n");
    }

    let entries = decryptor.list_files()?;

    println!("File list ({} entries):", entries.len());
    println!(
        "{:<60} {:>15} {:>15}",
        "Name", "Original Size", "Encrypted Size"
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

/// verify command
fn cmd_verify(
    input: &str,
    password: Option<String>,
    password_file: Option<PathBuf>,
    quiet: bool,
) -> Result<u8> {
    let files = expand_input_pattern(input)?;
    let pwd = get_password(password, password_file, "Password: ")?;

    let mut all_correct = true;

    for file in &files {
        if !quiet {
            print!("Verifying {}... ", file.display());
        }

        match ArchiveDecryptor::open(file, &pwd) {
            Ok(_) => {
                if !quiet {
                    println!("OK");
                }
            }
            Err(CryptoError::InvalidPassword) => {
                if !quiet {
                    println!("Invalid password");
                }
                all_correct = false;
            }
            Err(e) => {
                if !quiet {
                    println!("Error: {}", e);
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
