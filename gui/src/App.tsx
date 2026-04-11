import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import "./App.css";

interface FileInfo {
  hint: string;
  aes_bits: number;
  is_valid_crypto: boolean;
}

interface FileEntryInfo {
  name: string;
  is_directory: boolean;
  original_size: number;
  compressed_size: number;
}

interface OpResult {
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

type Page = "home" | "encrypt" | "decrypt";

function formatSize(bytes: number): string {
  if (bytes >= 1024 * 1024 * 1024) return `${(bytes / (1024 ** 3)).toFixed(2)} GB`;
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 ** 2)).toFixed(2)} MB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(2)} KB`;
  return `${bytes} B`;
}

function parentDir(p: string): string {
  const sep = p.includes("\\") ? "\\" : "/";
  const parts = p.split(sep);
  parts.pop();
  return parts.join(sep);
}

function fileName(p: string): string {
  return p.split(/[/\\]/).pop() || p;
}

// ─── Encrypt Page ────────────────────────────────────────────────
function EncryptPage({ onBack }: { onBack: () => void }) {
  const [filePath, setFilePath] = useState("");
  const [password, setPassword] = useState("");
  const [hint, setHint] = useState("");
  const [outputDir, setOutputDir] = useState("");
  const [isBusy, setIsBusy] = useState(false);
  const [progress, setProgress] = useState<ProgressPayload | null>(null);
  const [status, setStatus] = useState("");
  const [statusType, setStatusType] = useState<"info" | "success" | "error">("info");

  const canGo = !!filePath && password.length > 0 && !isBusy;

  useEffect(() => {
    const u = listen<ProgressPayload>("progress", (e) => setProgress(e.payload));
    return () => { u.then((f) => f()); };
  }, []);

  useEffect(() => {
    if (filePath) setOutputDir(parentDir(filePath));
  }, [filePath]);

  async function pickFile() {
    const s = await open({ multiple: false });
    if (s) { setFilePath(s); setStatus(""); setProgress(null); }
  }

  async function pickOutputDir() {
    const s = await open({ directory: true });
    if (s) setOutputDir(s);
  }

  async function doEncrypt() {
    if (!canGo) return;
    const outName = fileName(filePath) + ".ocrypto";
    const outPath = await save({
      defaultPath: outputDir ? `${outputDir}/${outName}` : outName,
      filters: [{ name: "OpenCryptor Archive", extensions: ["ocrypto"] }],
    });
    if (!outPath) return;

    setIsBusy(true);
    setProgress(null);
    setStatus("Encrypting...");
    setStatusType("info");
    try {
      const r = await invoke<OpResult>("cmd_encrypt_file", {
        inputPath: filePath, outputPath: outPath, password, hint, compress: false,
      });
      if (r.success) {
        setStatus(`Encrypted:\n${r.files.join("\n")}`);
        setStatusType("success");
      } else {
        setStatus(`Failed: ${r.error}`);
        setStatusType("error");
      }
    } catch (e) {
      setStatus(`Error: ${e}`);
      setStatusType("error");
    } finally {
      setIsBusy(false);
    }
  }

  return (
    <div className="page">
      <button className="back-btn" onClick={onBack}>&larr; Back</button>
      <h2>Encrypt File</h2>

      <label>File to encrypt</label>
      <div className="row">
        <input type="text" value={filePath} readOnly onClick={pickFile} placeholder="Select a file..." />
        <button onClick={pickFile}>Browse</button>
      </div>

      <label>Password</label>
      <input type="password" value={password} onChange={(e) => setPassword(e.target.value)} placeholder="Enter password" />

      <label>Password hint <span className="optional">(optional)</span></label>
      <input type="text" value={hint} onChange={(e) => setHint(e.target.value)} placeholder="e.g. favorite pet" />

      <label>Output directory</label>
      <div className="row">
        <input type="text" value={outputDir} readOnly onClick={pickOutputDir} placeholder="Same as input file" />
        <button onClick={pickOutputDir}>Change</button>
      </div>

      <button className="action-btn encrypt-btn" onClick={doEncrypt} disabled={!canGo}>
        {isBusy ? "Encrypting..." : "Encrypt"}
      </button>

      {(isBusy || progress) && (
        <div className="progress-section">
          <div className="progress-bar">
            <div className={`progress-fill${isBusy && (!progress || progress.percent === 0) ? ' progress-indeterminate' : ''}`}
              style={progress && progress.percent > 0 ? { width: `${progress.percent}%` } : undefined} />
          </div>
          {progress && <div className="progress-text">
            <span>{progress.percent.toFixed(1)}%</span>
            <span>{progress.filename}</span>
          </div>}
        </div>
      )}

      {status && <div className={`status status-${statusType}`}><pre>{status}</pre></div>}
    </div>
  );
}

// ─── Decrypt Page ────────────────────────────────────────────────
function DecryptPage({ onBack }: { onBack: () => void }) {
  const [filePath, setFilePath] = useState("");
  const [password, setPassword] = useState("");
  const [outputDir, setOutputDir] = useState("");
  const [fileInfo, setFileInfo] = useState<FileInfo | null>(null);
  const [fileList, setFileList] = useState<FileEntryInfo[]>([]);
  const [verified, setVerified] = useState(false);
  const [isBusy, setIsBusy] = useState(false);
  const [progress, setProgress] = useState<ProgressPayload | null>(null);
  const [status, setStatus] = useState("");
  const [statusType, setStatusType] = useState<"info" | "success" | "error">("info");

  const isValid = fileInfo?.is_valid_crypto ?? false;
  const canDecrypt = !!filePath && !!password && !!outputDir && verified && !isBusy;

  useEffect(() => {
    const u = listen<ProgressPayload>("progress", (e) => setProgress(e.payload));
    return () => { u.then((f) => f()); };
  }, []);

  useEffect(() => {
    if (filePath) setOutputDir(parentDir(filePath));
  }, [filePath]);

  useEffect(() => { setVerified(false); setFileList([]); }, [password]);

  async function pickFile() {
    const s = await open({
      multiple: false,
      filters: [{ name: "Encrypted Files", extensions: ["crypto", "ocrypto"] }],
    });
    if (s) await loadFile(s);
  }

  async function loadFile(path: string) {
    setFilePath(path);
    setFileInfo(null); setFileList([]); setVerified(false);
    setStatus(""); setProgress(null);
    try {
      const info = await invoke<FileInfo>("cmd_get_file_info", { path });
      setFileInfo(info);
      if (info.is_valid_crypto) {
        setStatus(`AES-${info.aes_bits} encrypted` + (info.hint ? ` | Hint: "${info.hint}"` : ""));
        setStatusType("info");
      } else {
        setStatus("This file is not a valid encrypted archive");
        setStatusType("error");
      }
    } catch (e) {
      setStatus(`Error reading file: ${e}`);
      setStatusType("error");
    }
  }

  async function pickOutputDir() {
    const s = await open({ directory: true });
    if (s) setOutputDir(s);
  }

  async function verifyPassword() {
    if (!filePath || !password || !isValid) return;
    try {
      const ok = await invoke<boolean>("cmd_verify_password", { path: filePath, password });
      if (ok) {
        setVerified(true);
        setStatus("Password correct!");
        setStatusType("success");
        const files = await invoke<FileEntryInfo[]>("cmd_list_files", { path: filePath, password });
        setFileList(files);
      } else {
        setVerified(false); setFileList([]);
        setStatus("Wrong password");
        setStatusType("error");
      }
    } catch (e) {
      setStatus(`Error: ${e}`);
      setStatusType("error");
    }
  }

  async function doDecrypt() {
    if (!canDecrypt) return;
    setIsBusy(true);
    setProgress(null);
    setStatus("Decrypting...");
    setStatusType("info");
    try {
      const r = await invoke<OpResult>("cmd_decrypt_file", { path: filePath, password, outputDir });
      if (r.success) {
        setStatus(`Decrypted ${r.files.length} file(s):\n${r.files.join("\n")}`);
        setStatusType("success");
      } else {
        setStatus(`Failed: ${r.error}`);
        setStatusType("error");
      }
    } catch (e) {
      setStatus(`Error: ${e}`);
      setStatusType("error");
    } finally {
      setIsBusy(false);
    }
  }

  // Listen for drag-drop on decrypt page
  useEffect(() => {
    const u = listen<{ paths: string[] }>("tauri://drag-drop", (e) => {
      if (e.payload.paths?.length) loadFile(e.payload.paths[0]);
    });
    return () => { u.then((f) => f()); };
  }, []);

  return (
    <div className="page">
      <button className="back-btn" onClick={onBack}>&larr; Back</button>
      <h2>Decrypt File</h2>

      <label>Encrypted file</label>
      <div className="row">
        <input type="text" value={filePath} readOnly onClick={pickFile} placeholder="Select .crypto / .ocrypto file..." />
        <button onClick={pickFile}>Browse</button>
      </div>

      <label>Password</label>
      <div className="row">
        <input
          type="password" value={password}
          onChange={(e) => setPassword(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && verifyPassword()}
          placeholder="Enter password"
        />
        <button onClick={verifyPassword} disabled={!filePath || !password || !isValid || isBusy}>
          Verify
        </button>
      </div>

      {fileList.length > 0 && (
        <>
          <label>Archive contents ({fileList.length})</label>
          <div className="file-list">
            {fileList.map((f, i) => (
              <div key={i} className="file-item">
                <span>{f.is_directory ? "\uD83D\uDCC1" : "\uD83D\uDCC4"} {f.name}</span>
                <span className="file-size">{formatSize(f.original_size)}</span>
              </div>
            ))}
          </div>
        </>
      )}

      <label>Output directory</label>
      <div className="row">
        <input type="text" value={outputDir} readOnly onClick={pickOutputDir} placeholder="Same as input file" />
        <button onClick={pickOutputDir}>Change</button>
      </div>

      <button className="action-btn decrypt-btn" onClick={doDecrypt} disabled={!canDecrypt}>
        {isBusy ? "Decrypting..." : "Decrypt"}
      </button>

      {(isBusy || progress) && (
        <div className="progress-section">
          <div className="progress-bar">
            <div className={`progress-fill${isBusy && (!progress || progress.percent === 0) ? ' progress-indeterminate' : ''}`}
              style={progress && progress.percent > 0 ? { width: `${progress.percent}%` } : undefined} />
          </div>
          {progress && <div className="progress-text">
            <span>{progress.percent.toFixed(1)}%</span>
            <span>{progress.filename}</span>
          </div>}
        </div>
      )}

      {status && <div className={`status status-${statusType}`}><pre>{status}</pre></div>}
    </div>
  );
}

// ─── Footer ──────────────────────────────────────────────────────
const APP_VERSION = "1.0.0";
const REPO_URL = "https://github.com/HXLH50K/OpenCryptor";

function Footer() {
  return (
    <footer className="app-footer">
      <span>OpenCryptor v{APP_VERSION}</span>
      <span> · </span>
      <a href={REPO_URL} target="_blank" rel="noopener noreferrer">{REPO_URL}</a>
    </footer>
  );
}

// ─── App (Router) ────────────────────────────────────────────────
function App() {
  const [page, setPage] = useState<Page>("home");

  if (page === "encrypt") return <main className="container"><EncryptPage onBack={() => setPage("home")} /><Footer /></main>;
  if (page === "decrypt") return <main className="container"><DecryptPage onBack={() => setPage("home")} /><Footer /></main>;

  return (
    <main className="container home">
      <h1>OpenCryptor</h1>
      <p className="subtitle">Encrypt & decrypt files compatible with MacPaw Encrypto</p>
      <div className="home-buttons">
        <button className="home-btn encrypt-btn" onClick={() => setPage("encrypt")}>
          <span className="home-btn-icon">&#x1F512;</span>
          <span className="home-btn-label">Encrypt</span>
          <span className="home-btn-desc">Protect a file with a password</span>
        </button>
        <button className="home-btn decrypt-btn" onClick={() => setPage("decrypt")}>
          <span className="home-btn-icon">&#x1F513;</span>
          <span className="home-btn-label">Decrypt</span>
          <span className="home-btn-desc">Open an encrypted .crypto file</span>
        </button>
      </div>
      <Footer />
    </main>
  );
}

export default App;
