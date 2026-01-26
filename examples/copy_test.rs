//! 简单文件复制测试 - 用于验证内存占用
//! 
//! cargo run --release --example copy_test -- <源文件> <目标文件>

use std::fs::File;
use std::io::{Read, Write};
use std::env;
use std::time::Instant;

fn main() {
    let args: Vec<String> = env::args().collect();
    
    if args.len() < 3 {
        eprintln!("用法: {} <源文件> <目标文件>", args[0]);
        std::process::exit(1);
    }
    
    let src_path = &args[1];
    let dst_path = &args[2];
    
    println!("复制: {} -> {}", src_path, dst_path);
    println!("请监控任务管理器中进程的内存占用...");
    println!();
    
    let start = Instant::now();
    
    let mut src = File::open(src_path).expect("无法打开源文件");
    let mut dst = File::create(dst_path).expect("无法创建目标文件");
    
    const BUFFER_SIZE: usize = 1024 * 1024; // 1 MB
    let mut buffer = vec![0u8; BUFFER_SIZE];
    let mut total_bytes = 0u64;
    
    loop {
        let bytes_read = src.read(&mut buffer).expect("读取失败");
        if bytes_read == 0 {
            break;
        }
        dst.write_all(&buffer[..bytes_read]).expect("写入失败");
        total_bytes += bytes_read as u64;
        
        // 定期刷新
        if total_bytes % (64 * 1024 * 1024) == 0 {
            dst.sync_data().expect("刷新失败");
        }
    }
    
    let elapsed = start.elapsed();
    let mb = total_bytes as f64 / (1024.0 * 1024.0);
    let mb_per_sec = mb / elapsed.as_secs_f64();
    
    println!("完成! 总共: {:.2} MB, 耗时: {:.2} 秒, 速度: {:.2} MB/s", 
             mb, elapsed.as_secs_f64(), mb_per_sec);
}
