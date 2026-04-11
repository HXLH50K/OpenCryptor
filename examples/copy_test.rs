//! Simple file copy test - to verify memory usage
//! 
//! cargo run --release --example copy_test -- <source> <destination>

use std::fs::File;
use std::io::{Read, Write};
use std::env;
use std::time::Instant;

fn main() {
    let args: Vec<String> = env::args().collect();
    
    if args.len() < 3 {
        eprintln!("Usage: {} <source> <destination>", args[0]);
        std::process::exit(1);
    }
    
    let src_path = &args[1];
    let dst_path = &args[2];
    
    println!("Copy: {} -> {}", src_path, dst_path);
    println!("Monitor process memory usage in Task Manager...");
    println!();
    
    let start = Instant::now();
    
    let mut src = File::open(src_path).expect("Cannot open source file");
    let mut dst = File::create(dst_path).expect("Cannot create destination file");
    
    const BUFFER_SIZE: usize = 1024 * 1024; // 1 MB
    let mut buffer = vec![0u8; BUFFER_SIZE];
    let mut total_bytes = 0u64;
    
    loop {
        let bytes_read = src.read(&mut buffer).expect("Read failed");
        if bytes_read == 0 {
            break;
        }
        dst.write_all(&buffer[..bytes_read]).expect("Write failed");
        total_bytes += bytes_read as u64;
        
        // Periodic flush
        if total_bytes % (64 * 1024 * 1024) == 0 {
            dst.sync_data().expect("Flush failed");
        }
    }
    
    let elapsed = start.elapsed();
    let mb = total_bytes as f64 / (1024.0 * 1024.0);
    let mb_per_sec = mb / elapsed.as_secs_f64();
    
    println!("Done! Total: {:.2} MB, elapsed: {:.2} s, speed: {:.2} MB/s", 
             mb, elapsed.as_secs_f64(), mb_per_sec);
}
