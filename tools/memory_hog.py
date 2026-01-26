#!/usr/bin/env python3
"""
内存占用工具 - 用于测试在低内存环境下解密程序的行为
"""
import sys
import os
import time
import subprocess

def get_available_memory_gb():
    """获取当前可用内存（GB）"""
    try:
        import ctypes
        
        class MEMORYSTATUSEX(ctypes.Structure):
            _fields_ = [
                ("dwLength", ctypes.c_ulong),
                ("dwMemoryLoad", ctypes.c_ulong),
                ("ullTotalPhys", ctypes.c_ulonglong),
                ("ullAvailPhys", ctypes.c_ulonglong),
                ("ullTotalPageFile", ctypes.c_ulonglong),
                ("ullAvailPageFile", ctypes.c_ulonglong),
                ("ullTotalVirtual", ctypes.c_ulonglong),
                ("ullAvailVirtual", ctypes.c_ulonglong),
                ("ullAvailExtendedVirtual", ctypes.c_ulonglong),
            ]
        
        meminfo = MEMORYSTATUSEX()
        meminfo.dwLength = ctypes.sizeof(MEMORYSTATUSEX)
        ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(meminfo))
        return meminfo.ullAvailPhys / (1024 ** 3)
    except:
        return 0

def occupy_memory(leave_gb=1.0):
    """
    占用内存，只留下指定的 GB 数
    
    Args:
        leave_gb: 要保留的可用内存（GB）
    """
    available = get_available_memory_gb()
    print(f"当前可用内存: {available:.2f} GB")
    
    if available <= leave_gb:
        print(f"可用内存已经少于 {leave_gb} GB，无需占用")
        return []
    
    # 计算需要占用的内存
    to_occupy_gb = available - leave_gb
    to_occupy_mb = int(to_occupy_gb * 1024)
    
    print(f"将占用约 {to_occupy_gb:.2f} GB 内存...")
    
    # 每块 100 MB
    chunk_size_mb = 100
    chunks = []
    
    for i in range(to_occupy_mb // chunk_size_mb):
        try:
            # 分配并填充内存（确保实际占用）
            chunk = bytearray(chunk_size_mb * 1024 * 1024)
            for j in range(0, len(chunk), 4096):
                chunk[j] = 1
            chunks.append(chunk)
            
            current_available = get_available_memory_gb()
            print(f"\r已占用: {(i+1) * chunk_size_mb} MB, 剩余可用: {current_available:.2f} GB", end="", flush=True)
            
            if current_available <= leave_gb:
                print()
                break
        except MemoryError:
            print(f"\n内存分配失败，已占用 {len(chunks) * chunk_size_mb} MB")
            break
    
    current_available = get_available_memory_gb()
    print(f"\n完成！当前可用内存: {current_available:.2f} GB")
    
    return chunks

def main():
    leave_gb = 1.0
    if len(sys.argv) > 1:
        try:
            leave_gb = float(sys.argv[1])
        except ValueError:
            print(f"用法: python {sys.argv[0]} [保留的GB数]")
            print(f"示例: python {sys.argv[0]} 1.5")
            sys.exit(1)
    
    print("=" * 60)
    print("内存占用测试工具")
    print("=" * 60)
    print(f"目标: 保留 {leave_gb} GB 可用内存")
    print()
    
    chunks = occupy_memory(leave_gb)
    
    if not chunks:
        return
    
    print()
    print("=" * 60)
    print("内存已占用，现在请在另一个终端运行解密命令：")
    print()
    print("  cargo run --release -- decrypt 120554A.crypto -p 25788011 -o ./output")
    print()
    print("按 Ctrl+C 释放内存并退出...")
    print("=" * 60)
    
    try:
        while True:
            time.sleep(1)
            current_available = get_available_memory_gb()
            print(f"\r可用内存: {current_available:.2f} GB (按 Ctrl+C 退出)", end="", flush=True)
    except KeyboardInterrupt:
        print("\n\n释放内存...")
        chunks.clear()
        print("内存已释放")

if __name__ == "__main__":
    main()
