#!/usr/bin/env python3
"""
Memory hog tool - for testing decryption behavior in low memory conditions
"""
import sys
import os
import time
import subprocess

def get_available_memory_gb():
    """Get current available memory (GB)"""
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
    Occupy memory, leave only the specified GB available
    
    Args:
        leave_gb: Available memory to leave (GB)
    """
    available = get_available_memory_gb()
    print(f"Current available memory: {available:.2f} GB")
    
    if available <= leave_gb:
        print(f"Available memory already less than {leave_gb} GB, no need to occupy")
        return []
    
    # Calculate memory to occupy
    to_occupy_gb = available - leave_gb
    to_occupy_mb = int(to_occupy_gb * 1024)
    
    print(f"Will occupy approximately {to_occupy_gb:.2f} GB of memory...")
    
    # 100 MB per chunk
    chunk_size_mb = 100
    chunks = []
    
    for i in range(to_occupy_mb // chunk_size_mb):
        try:
            # Allocate and fill memory (ensure actual usage)
            chunk = bytearray(chunk_size_mb * 1024 * 1024)
            for j in range(0, len(chunk), 4096):
                chunk[j] = 1
            chunks.append(chunk)
            
            current_available = get_available_memory_gb()
            print(f"\rOccupied: {(i+1) * chunk_size_mb} MB, remaining available: {current_available:.2f} GB", end="", flush=True)
            
            if current_available <= leave_gb:
                print()
                break
        except MemoryError:
            print(f"\nMemory allocation failed，Occupied {len(chunks) * chunk_size_mb} MB")
            break
    
    current_available = get_available_memory_gb()
    print(f"\nDone! Current available memory: {current_available:.2f} GB")
    
    return chunks

def main():
    leave_gb = 1.0
    if len(sys.argv) > 1:
        try:
            leave_gb = float(sys.argv[1])
        except ValueError:
            print(f"Usage: python {sys.argv[0]} [GB_to_leave]")
            print(f"Example: python {sys.argv[0]} 1.5")
            sys.exit(1)
    
    print("=" * 60)
    print("Memory occupation test tool")
    print("=" * 60)
    print(f"Target: leave {leave_gb} GB available memory")
    print()
    
    chunks = occupy_memory(leave_gb)
    
    if not chunks:
        return
    
    print()
    print("=" * 60)
    print("Memory occupied. Now run decryption command in another terminal:")
    print()
    print("  cargo run --release -- decrypt 120554A.crypto -p 25788011 -o ./output")
    print()
    print("Press Ctrl+C to release memory and exit...")
    print("=" * 60)
    
    try:
        while True:
            time.sleep(1)
            current_available = get_available_memory_gb()
            print(f"\rAvailable memory: {current_available:.2f} GB (Press Ctrl+C to exit)", end="", flush=True)
    except KeyboardInterrupt:
        print("\n\nReleasing memory...")
        chunks.clear()
        print("Memory released")

if __name__ == "__main__":
    main()
