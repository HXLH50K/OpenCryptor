import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import "./App.css";

interface FileInfo {
  hint: string;
  aes_bits: number;
  encrypt_directory: boolean;
  encrypt_files: boolean;
  hmac_directory: boolean;
  hmac_files: boolean;
}

interface FileEntryInfo {
  name: string;
  is_directory: boolean;
  original_size: number;
  compressed_size: number;
}

interface DecryptResult {
  success: boolean;
  files: string[];
  error: string | null;
}

interface ProgressPayload {
  current: number;
  total: number;
  filename: string;
  percent: number;
}

function formatSize(bytes: number): string {
  if (bytes >= 1024 * 1024 * 1024) {
    return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  } else if (bytes >= 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  } else if (bytes >= 1024) {
    return `${(bytes / 1024).toFixed(2)} KB`;
  } else {
    return `${bytes} B`;
  }
}

function App() {
  const [filePath, setFilePath] = useState<string>("");
  const [password, setPassword] = useState<string>("");
  const [outputDir, setOutputDir] = useState<string>("");
  const [fileInfo, setFileInfo] = useState<FileInfo | null>(null);
  const [fileList, setFileList] = useState<FileEntryInfo[]>([]);
  const [status, setStatus] = useState<string>("");
  const [isDecrypting, setIsDecrypting] = useState<boolean>(false);
  const [progress, setProgress] = useState<ProgressPayload | null>(null);

  // 监听解密进度事件
  useEffect(() => {
    const unlisten = listen<ProgressPayload>("decrypt-progress", (event) => {
      setProgress(event.payload);
    });

    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  async function handleSelectFile() {
    const selected = await open({
      multiple: false,
      filters: [{ name: "Crypto Files", extensions: ["crypto"] }],
    });
    if (selected) {
      setFilePath(selected);
      setFileInfo(null);
      setFileList([]);
      setStatus("");
      setProgress(null);

      // 自动获取文件信息
      try {
        const info = await invoke<FileInfo>("cmd_get_file_info", { path: selected });
        setFileInfo(info);
        setStatus(`✅ 文件加载成功`);
      } catch (e) {
        setStatus(`❌ 错误: ${e}`);
      }
    }
  }

  async function handleSelectOutputDir() {
    const selected = await open({
      directory: true,
    });
    if (selected) {
      setOutputDir(selected);
    }
  }

  async function handleVerifyPassword() {
    if (!filePath || !password) {
      setStatus("请先选择文件并输入密码");
      return;
    }

    try {
      const result = await invoke<boolean>("cmd_verify_password", {
        path: filePath,
        password: password,
      });

      if (result) {
        setStatus("✅ 密码正确!");
        // 自动列出文件
        const files = await invoke<FileEntryInfo[]>("cmd_list_files", {
          path: filePath,
          password: password,
        });
        setFileList(files);
      } else {
        setStatus("❌ 密码错误!");
        setFileList([]);
      }
    } catch (e) {
      setStatus(`❌ 错误: ${e}`);
    }
  }

  async function handleDecrypt() {
    if (!filePath || !password || !outputDir) {
      setStatus("请填写所有必填项");
      return;
    }

    setIsDecrypting(true);
    setProgress(null);
    setStatus("🔄 正在解密...");

    try {
      const result = await invoke<DecryptResult>("cmd_decrypt_file", {
        path: filePath,
        password: password,
        outputDir: outputDir,
      });

      setProgress(null);

      if (result.success) {
        setStatus(`✅ 解密成功! 共 ${result.files.length} 个文件:\n${result.files.join("\n")}`);
      } else {
        setStatus(`❌ 解密失败: ${result.error}`);
      }
    } catch (e) {
      setStatus(`❌ 错误: ${e}`);
    } finally {
      setIsDecrypting(false);
    }
  }

  return (
    <main className="container">
      <h1>🔐 OpenCryptor</h1>
      <p className="subtitle">MacPaw Encrypto 兼容解密工具</p>

      <div className="section">
        <h2>1. 选择文件</h2>
        <div className="row">
          <input
            type="text"
            placeholder="点击选择 .crypto 文件"
            value={filePath}
            readOnly
            onClick={handleSelectFile}
          />
          <button onClick={handleSelectFile}>浏览</button>
        </div>

        {fileInfo && (
          <div className="file-info">
            <p>🔑 AES-{fileInfo.aes_bits} 加密</p>
            {fileInfo.hint && <p>💡 密码提示: "{fileInfo.hint}"</p>}
          </div>
        )}
      </div>

      <div className="section">
        <h2>2. 输入密码</h2>
        <div className="row">
          <input
            type="password"
            placeholder="输入密码"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && handleVerifyPassword()}
          />
          <button onClick={handleVerifyPassword} disabled={!filePath || !password}>
            验证
          </button>
        </div>
      </div>

      {fileList.length > 0 && (
        <div className="section">
          <h2>📂 文件列表</h2>
          <div className="file-list">
            {fileList.map((file, index) => (
              <div key={index} className="file-item">
                <span>{file.is_directory ? "📁" : "📄"} {file.name}</span>
                <span className="file-size">{formatSize(file.original_size)}</span>
              </div>
            ))}
          </div>
        </div>
      )}

      <div className="section">
        <h2>3. 选择输出目录</h2>
        <div className="row">
          <input
            type="text"
            placeholder="点击选择输出目录"
            value={outputDir}
            readOnly
            onClick={handleSelectOutputDir}
          />
          <button onClick={handleSelectOutputDir}>浏览</button>
        </div>
      </div>

      <div className="section">
        <button
          className="decrypt-btn"
          onClick={handleDecrypt}
          disabled={!filePath || !password || !outputDir || isDecrypting}
        >
          {isDecrypting ? "🔄 解密中..." : "🔓 开始解密"}
        </button>
      </div>

      {/* 进度条 */}
      {progress && (
        <div className="progress-section">
          <div className="progress-bar">
            <div
              className="progress-fill"
              style={{ width: `${progress.percent}%` }}
            />
          </div>
          <div className="progress-text">
            <span>{progress.percent.toFixed(1)}%</span>
            <span>{formatSize(progress.current)} / {formatSize(progress.total)}</span>
          </div>
          <div className="progress-filename">{progress.filename}</div>
        </div>
      )}

      {status && (
        <div className="status">
          <pre>{status}</pre>
        </div>
      )}
    </main>
  );
}

export default App;
