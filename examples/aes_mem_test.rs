//! AES 解密内存测试
//! 
//! cargo run --release --example aes_mem_test

use std::time::Instant;
use aes::cipher::{BlockDecryptMut, KeyIvInit, block_padding::NoPadding};

type Aes256CbcDec = cbc::Decryptor<aes::Aes256>;

fn main() {
    println!("AES 解密内存测试");
    println!("请监控内存占用...\n");
    
    // 模拟解密 3.68 GB 数据
    const CHUNK_SIZE: usize = 1024 * 1024; // 1 MB
    const TOTAL_SIZE: usize = 3768 * 1024 * 1024; // ~3.68 GB
    const NUM_CHUNKS: usize = TOTAL_SIZE / CHUNK_SIZE;
    
    let key = [0u8; 32];
    let mut iv = [0u8; 16];
    let mut buffer = vec![0u8; CHUNK_SIZE];
    
    let start = Instant::now();
    
    for i in 0..NUM_CHUNKS {
        // 模拟原地解密
        let decryptor = Aes256CbcDec::new_from_slices(&key, &iv)
            .expect("创建解密器失败");
        decryptor.decrypt_padded_mut::<NoPadding>(&mut buffer)
            .expect("解密失败");
        
        // 更新 IV（模拟 CBC 链接）
        iv.copy_from_slice(&buffer[buffer.len()-16..]);
        
        if i % 100 == 0 {
            let progress = (i + 1) as f64 / NUM_CHUNKS as f64 * 100.0;
            print!("\r进度: {:.1}%", progress);
        }
    }
    
    let elapsed = start.elapsed();
    println!("\n\n完成! 耗时: {:.2} 秒", elapsed.as_secs_f64());
}
