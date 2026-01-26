#!/usr/bin/env python3
"""
进程内存监控工具
用法: python tools/mem_monitor.py <命令>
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
    """监控进程的内存使用"""
    try:
        ps_proc = psutil.Process(proc.pid)
    except psutil.NoSuchProcess:
        return

    peak_memory = 0
    samples = []

    print(f"\n{'时间':>6}  {'当前内存':>12}  {'峰值内存':>12}  {'状态'}")
    print("-" * 50)

    start_time = time.time()

    while proc.poll() is None:
        try:
            mem_info = ps_proc.memory_info()
            current_memory = mem_info.private  # Private Bytes
            # 备选: mem_info.rss (Working Set)
        except (psutil.NoSuchProcess, psutil.AccessDenied):
            break

        if current_memory > peak_memory:
            peak_memory = current_memory

        samples.append(current_memory)
        elapsed = time.time() - start_time

        print(
            f"\r{elapsed:6.1f}s  {format_bytes(current_memory):>12}  {format_bytes(peak_memory):>12}  运行中...",
            end="",
            flush=True,
        )

        time.sleep(0.1)  # 100ms 采样间隔

    elapsed = time.time() - start_time
    print(
        f"\r{elapsed:6.1f}s  {'---':>12}  {format_bytes(peak_memory):>12}  已结束    "
    )
    print("-" * 50)
    print(f"\n📊 内存统计:")
    print(f"   峰值内存 (Private Bytes): {format_bytes(peak_memory)}")
    if samples:
        avg_memory = sum(samples) / len(samples)
        print(f"   平均内存: {format_bytes(avg_memory)}")
        print(f"   采样次数: {len(samples)}")


def main():
    if len(sys.argv) < 2:
        print(f"用法: python {sys.argv[0]} <命令>")
        print(
            f'示例: python {sys.argv[0]} "cargo run --release -- decrypt file.crypto -p password -o ./output"'
        )
        sys.exit(1)

    command = " ".join(sys.argv[1:])
    print(f"🔍 监控命令: {command}")
    print("=" * 50)

    # 启动进程
    proc = subprocess.Popen(
        command,
        shell=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )

    # 在线程中读取输出
    def read_output():
        for line in proc.stdout:
            pass  # 静默读取，避免阻塞

    output_thread = threading.Thread(target=read_output, daemon=True)
    output_thread.start()

    # 监控内存
    monitor_process(proc)

    proc.wait()
    print(f"\n✅ 进程退出码: {proc.returncode}")


if __name__ == "__main__":
    main()
