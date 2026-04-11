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
  const [outputDir, setOutputDir] = useState<string>(
    localStorage.getItem("opencryptor_output_dir") || ""
  );
  const [fileInfo, setFileInfo] = useState<FileInfo | null>(null);
  const [fileList, setFileList] = useState<FileEntryInfo[]>([]);
  const [status, setStatus] = useState<string>("");
  const [isDecrypting, setIsDecrypting] = useState<boolean>(false);
  const [progress, setProgress] = useState<ProgressPayload | null>(null);
  const [statusType, setStatusType] = useState<"info" | "success" | "error">("info");

  // Listen for decryption progress events
  useEffect(() => {
    const unlisten = listen<ProgressPayload>("decrypt-progress", (event) => {
      setProgress(event.payload);
    });

    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  // Handle file drop via Tauri drag-drop event
  useEffect(() => {
    const unlisten = listen<{ paths: string[] }>("tauri://drag-drop", (event) => {
      const paths = event.payload.paths;
      if (paths && paths.length > 0) {
        const droppedFile = paths[0];
        if (droppedFile.endsWith(".crypto") || droppedFile.endsWith(".ocrypto")) {
          loadFile(droppedFile);
        } else {
          setStatus("Please drop a .crypto or .ocrypto file");
          setStatusType("error");
        }
      }
    });
    return () => { unlisten.then((fn) => fn()); };
  }, []);

  async function loadFile(path: string) {
    setFilePath(path);
    setFileInfo(null);
    setFileList([]);
    setStatus("");
    setProgress(null);
    try {
      const info = await invoke<FileInfo>("cmd_get_file_info", { path });
      setFileInfo(info);
      setStatus("File loaded");
      setStatusType("info");
    } catch (e) {
      setStatus(`Failed to read file: ${e}`);
      setStatusType("error");
    }
  }

  async function handleSelectFile() {
    const selected = await open({
      multiple: false,
      filters: [{ name: "Crypto Files", extensions: ["crypto", "ocrypto"] }],
    });
    if (selected) {
      await loadFile(selected);
    }
  }

  async function handleSelectOutputDir() {
    const selected = await open({
      directory: true,
    });
    if (selected) {
      setOutputDir(selected);
      localStorage.setItem("opencryptor_output_dir", selected);
    }
  }

  async function handleVerifyPassword() {
    if (!filePath || !password) {
      setStatus("Please select a file and enter password");
      setStatusType("error");
      return;
    }

    try {
      const result = await invoke<boolean>("cmd_verify_password", {
        path: filePath,
        password: password,
      });

      if (result) {
        setStatus("Password correct!");
        setStatusType("success");
        // Auto-list files
        const files = await invoke<FileEntryInfo[]>("cmd_list_files", {
          path: filePath,
          password: password,
        });
        setFileList(files);
      } else {
        setStatus("Invalid password!");
        setStatusType("error");
        setFileList([]);
      }
    } catch (e) {
      setStatus(`Verification failed: ${e}`);
      setStatusType("error");
    }
  }

  async function handleDecrypt() {
    if (!filePath || !password || !outputDir) {
      setStatus("Please fill in all required fields");
      setStatusType("error");
      return;
    }

    setIsDecrypting(true);
    setProgress(null);
    setStatus("Decrypting...");
    setStatusType("info");

    try {
      const result = await invoke<DecryptResult>("cmd_decrypt_file", {
        path: filePath,
        password: password,
        outputDir: outputDir,
      });

      setProgress(null);

      if (result.success) {
        setStatus(`Decryption successful! ${result.files.length} file(s):\n${result.files.join("\n")}`);
        setStatusType("success");
      } else {
        setStatus(`Decryption failed: ${result.error}`);
        setStatusType("error");
      }
    } catch (e) {
      setStatus(`Decryption error: ${e}`);
      setStatusType("error");
    } finally {
      setIsDecrypting(false);
    }
  }

  return (
    <main className="container">
      <h1>🔐 OpenCryptor</h1>
      <p className="subtitle">MacPaw Encrypto compatible decryption tool</p>
      <p className="drop-hint">Drop .crypto / .ocrypto files here</p>

      <div className="section">
        <h2>1. Select File</h2>
        <div className="row">
          <input
            type="text"
            placeholder="Click to select .crypto file"
            value={filePath}
            readOnly
            onClick={handleSelectFile}
          />
          <button onClick={handleSelectFile}>Browse</button>
        </div>

        {fileInfo && (
          <div className="file-info">
            <p>🔑 AES-{fileInfo.aes_bits} encrypted</p>
            {fileInfo.hint && <p>💡 Password hint: "{fileInfo.hint}"</p>}
          </div>
        )}
      </div>

      <div className="section">
        <h2>2. Enter Password</h2>
        <div className="row">
          <input
            type="password"
            placeholder="Enter password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            onKeyDown={(e) => e.key === "Enter" && handleVerifyPassword()}
          />
          <button onClick={handleVerifyPassword} disabled={!filePath || !password}>
            Verify
          </button>
        </div>
      </div>

      {fileList.length > 0 && (
        <div className="section">
          <h2>📂 File List</h2>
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
        <h2>3. Select Output Directory</h2>
        <div className="row">
          <input
            type="text"
            placeholder="Click to select output directory"
            value={outputDir}
            readOnly
            onClick={handleSelectOutputDir}
          />
          <button onClick={handleSelectOutputDir}>Browse</button>
        </div>
      </div>

      <div className="section">
        <button
          className="decrypt-btn"
          onClick={handleDecrypt}
          disabled={!filePath || !password || !outputDir || isDecrypting}
        >
          {isDecrypting ? "🔄 Decrypting..." : "🔓 Decrypt"}
        </button>
      </div>

      {/* Progress bar */}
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
        <div className={`status status-${statusType}`}>
          <pre>{status}</pre>
        </div>
      )}
    </main>
  );
}

export default App;
