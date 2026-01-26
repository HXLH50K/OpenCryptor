#!/usr/bin/env python3
"""
简单的文件复制测试 - 用于对比内存占用
"""
import sys
import time


def copy_file_simple(src, dst):
    """使用简单的方式复制文件"""
    with open(src, "rb") as fin:
        with open(dst, "wb") as fout:
            while True:
                chunk = fin.read(1024 * 1024)  # 1 MB
                if not chunk:
                    break
                fout.write(chunk)


def copy_file_unbuffered(src, dst):
    """使用无缓冲方式复制文件"""
    import os

    # 使用较大的缓冲区但手动控制
    BUFFER_SIZE = 1024 * 1024  # 1 MB

    with open(src, "rb", buffering=0) as fin:
        with open(dst, "wb", buffering=0) as fout:
            while True:
                chunk = fin.read(BUFFER_SIZE)
                if not chunk:
                    break
                fout.write(chunk)
                # 强制刷新
                fout.flush()
                os.fsync(fout.fileno())


if __name__ == "__main__":
    if len(sys.argv) < 3:
        print(f"用法: python {sys.argv[0]} <源文件> <目标文件> [unbuffered]")
        sys.exit(1)

    src = sys.argv[1]
    dst = sys.argv[2]
    unbuffered = len(sys.argv) > 3 and sys.argv[3] == "unbuffered"

    print(f"复制: {src} -> {dst}")
    print(f"模式: {'无缓冲' if unbuffered else '标准'}")
    print("请监控任务管理器中 python.exe 的内存占用...")
    print()

    start = time.time()

    if unbuffered:
        copy_file_unbuffered(src, dst)
    else:
        copy_file_simple(src, dst)

    elapsed = time.time() - start
    print(f"\n完成! 耗时: {elapsed:.2f} 秒")
