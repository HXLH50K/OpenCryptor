//! AES decryption memory test
//! 
//! cargo run --release --example aes_mem_test

use std::time::Instant;
use aes::cipher::{BlockDecryptMut, KeyIvInit, block_padding::NoPadding};

type Aes256CbcDec = cbc::Decryptor<aes::Aes256>;

fn main() {
    println!("AES decryption memory test");
    println!("Monitor memory usage...\n");
    
    // Simulate decrypting 3.68 GB data
    const CHUNK_SIZE: usize = 1024 * 1024; // 1 MB
    const TOTAL_SIZE: usize = 3768 * 1024 * 1024; // ~3.68 GB
    const NUM_CHUNKS: usize = TOTAL_SIZE / CHUNK_SIZE;
    
    let key = [0u8; 32];
    let mut iv = [0u8; 16];
    let mut buffer = vec![0u8; CHUNK_SIZE];
    
    let start = Instant::now();
    
    for i in 0..NUM_CHUNKS {
        // Simulate in-place decryption
        let decryptor = Aes256CbcDec::new_from_slices(&key, &iv)
            .expect("Failed to create decryptor");
        decryptor.decrypt_padded_mut::<NoPadding>(&mut buffer)
            .expect("Decryption failed");
        
        // Update IV (simulate CBC chaining)
        iv.copy_from_slice(&buffer[buffer.len()-16..]);
        
        if i % 100 == 0 {
            let progress = (i + 1) as f64 / NUM_CHUNKS as f64 * 100.0;
            print!("\rProgress: {:.1}%", progress);
        }
    }
    
    let elapsed = start.elapsed();
    println!("\n\nDone! Elapsed: {:.2} s", elapsed.as_secs_f64());
}
