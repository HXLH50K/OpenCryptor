#!/usr/bin/env python3
"""
Simple file copy test - to compare memory usage
"""
import sys
import time


def copy_file_simple(src, dst):
    """Copy file using simple method"""
    with open(src, "rb") as fin:
        with open(dst, "wb") as fout:
            while True:
                chunk = fin.read(1024 * 1024)  # 1 MB
                if not chunk:
                    break
                fout.write(chunk)


def copy_file_unbuffered(src, dst):
    """Copy file using unbuffered method"""
    import os

    # Use larger buffer with manual control
    BUFFER_SIZE = 1024 * 1024  # 1 MB

    with open(src, "rb", buffering=0) as fin:
        with open(dst, "wb", buffering=0) as fout:
            while True:
                chunk = fin.read(BUFFER_SIZE)
                if not chunk:
                    break
                fout.write(chunk)
                # Force flush
                fout.flush()
                os.fsync(fout.fileno())


if __name__ == "__main__":
    if len(sys.argv) < 3:
        print(f"Usage: python {sys.argv[0]} <source> <destination> [unbuffered]")
        sys.exit(1)

    src = sys.argv[1]
    dst = sys.argv[2]
    unbuffered = len(sys.argv) > 3 and sys.argv[3] == "unbuffered"

    print(f"Copy: {src} -> {dst}")
    print(f"Mode: {'unbuffered' if unbuffered else 'standard'}")
    print("Monitor python.exe memory usage in Task Manager...")
    print()

    start = time.time()

    if unbuffered:
        copy_file_unbuffered(src, dst)
    else:
        copy_file_simple(src, dst)

    elapsed = time.time() - start
    print(f"\nDone! Elapsed: {elapsed:.2f} s")
