#!/usr/bin/env python3
"""
Process memory monitor tool
Usage: python tools/mem_monitor.py <command>
"""
import sys
import subprocess
import time
import psutil
import threading


def format_bytes(size):
    for unit in ["B", "KB", "MB", "GB"]:
        if abs(size) < 1024.0:
            return f"{size:.1f} {unit}"
        size /= 1024.0
    return f"{size:.1f} TB"


def monitor_process(proc):
    """Monitor process memory usage"""
    try:
        ps_proc = psutil.Process(proc.pid)
    except psutil.NoSuchProcess:
        return

    peak_memory = 0
    samples = []

    print(f"\n{'Time':>6}  {'Current Mem':>12}  {'Peak Mem':>12}  {'Status'}")
    print("-" * 50)

    start_time = time.time()

    while proc.poll() is None:
        try:
            mem_info = ps_proc.memory_info()
            current_memory = mem_info.private  # Private Bytes
            # Alternative: mem_info.rss (Working Set)
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            break

        if current_memory > peak_memory:
            peak_memory = current_memory

        samples.append(current_memory)
        elapsed = time.time() - start_time

        print(
            f"\r{elapsed:6.1f}s  {format_bytes(current_memory):>12}  {format_bytes(peak_memory):>12}  Running...",
            end="",
            flush=True,
        )

        time.sleep(0.1)  # 100ms sampling interval

    elapsed = time.time() - start_time
    print(
        f"\r{elapsed:6.1f}s  {'---':>12}  {format_bytes(peak_memory):>12}  Finished    "
    )
    print("-" * 50)
    print(f"\nMemory statistics:")
    print(f"   Peak Mem (Private Bytes): {format_bytes(peak_memory)}")
    if samples:
        avg_memory = sum(samples) / len(samples)
        print(f"   Average Memory: {format_bytes(avg_memory)}")
        print(f"   Sample Count: {len(samples)}")


def main():
    if len(sys.argv) < 2:
        print(f"Usage: python {sys.argv[0]} <command>")
        print(
            f'Example: python {sys.argv[0]} "cargo run --release -- decrypt file.crypto -p password -o ./output"'
        )
        sys.exit(1)

    command = " ".join(sys.argv[1:])
    print(f"🔍 Monitoring command: {command}")
    print("=" * 50)

    # Starting process
    proc = subprocess.Popen(
        command,
        shell=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )

    # Reading output in thread
    def read_output():
        for line in proc.stdout:
            pass  # Silently read to avoid blocking

    output_thread = threading.Thread(target=read_output, daemon=True)
    output_thread.start()

    # Monitor memory
    monitor_process(proc)

    proc.wait()
    print(f"\nProcess exit code: {proc.returncode}")


if __name__ == "__main__":
    main()
