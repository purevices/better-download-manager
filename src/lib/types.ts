// TypeScript mirror of docs/ipc-contract.md. Keep the two in sync.

export type DownloadStatus =
  | "queued"
  | "probing"
  | "downloading"
  | "paused"
  | "verifying"
  | "completed"
  | "error"
  | "needs_refresh";

export type Priority = "low" | "normal" | "high";
export type Category = "video" | "audio" | "archive" | "program" | "document" | "image" | "other";
export type SpeedMode = "low" | "medium" | "high";

export type DownloadKind = "http" | "media" | "torrent";

export interface ToolStatus {
  ytDlp: boolean;
  ffmpeg: boolean;
  torrents: boolean;
}

export interface Download {
  kind?: DownloadKind;
  fragmentCount?: number | null;
  uploadedBytes?: number;
  uploadSpeedBps?: number;
  seeding?: boolean;
  fragmentsDone?: number;
  id: string;
  url: string;
  finalUrl: string | null;
  fileName: string;
  saveDir: string;
  totalBytes: number | null;
  downloadedBytes: number;
  status: DownloadStatus;
  error: string | null;
  httpStatus: number | null;
  speedBps: number;
  etaSecs: number | null;
  connections: number;
  resumable: boolean;
  priority: Priority;
  category: Category;
  addedAt: number;
  completedAt: number | null;
  webPage: string | null;
  expectedChecksum?: string | null;
  checksum?: string | null;
  serverChecksum?: string | null;
  speedLimitBps?: number | null;
  retryAt?: number | null;
  retryCount?: number;
}

export interface ProgressUpdate {
  uploadedBytes?: number;
  uploadSpeedBps?: number;
  id: string;
  downloadedBytes: number;
  totalBytes: number | null;
  speedBps: number;
  etaSecs: number | null;
  connections: number;
  status: DownloadStatus;
}

export type EngineEvent =
  | { type: "settingsChanged"; settings: Settings }
  | { type: "snapshot"; downloads: Download[] }
  | { type: "progress"; updates: ProgressUpdate[]; globalDownBps: number; globalUpBps: number }
  | { type: "added"; download: Download }
  | { type: "updated"; download: Download }
  | { type: "removed"; id: string };

export interface Segment {
  index: number;
  start: number;
  end: number;
  downloaded: number;
  state: "active" | "idle" | "done" | "failed";
  speedBps: number;
}

export interface Connection {
  id: number;
  host: string;
  remoteAddr: string | null;
  speedBps: number;
  bytes: number;
  state: "connecting" | "active" | "idle" | "failed";
}

export interface DownloadDetail {
  download: Download;
  segments: Segment[];
  connections: Connection[];
}

export interface ProbeResult {
  url: string;
  finalUrl: string;
  fileName: string;
  totalBytes: number | null;
  resumable: boolean;
  mime: string | null;
  category: Category;
}

export interface AddDownloadRequest {
  kind?: DownloadKind;
  url: string;
  fileName: string | null;
  saveDir: string | null;
  headers: Record<string, string> | null;
  referrer: string | null;
  startPaused: boolean;
  priority: Priority;
  connections: number | null;
  expectedChecksum?: string | null;
  speedLimitBps?: number | null;
}

export interface Schedule {
  start: number;
  stop: number;
  wake: boolean;
}

export interface Settings {
  downloadDir: string;
  maxConcurrent: number;
  maxConnectionsPerDownload: number;
  speedLimitEnabled: boolean;
  speedLimitBps: number | null;
  speedMode: SpeedMode;
  preventSleep: boolean;
  startWithWindows: boolean;
  checkUpdates: boolean;
  closeToTray: boolean;
  notifications: boolean;
  monitorClipboard: boolean;
  maxRetries: number;
  categoryDirs: Partial<Record<Category, string>>;
  schedule: Schedule | null;
  allowTorrents: boolean;
  seedTorrents: boolean;
  torrentUploadBps: number | null;
  mediaHeight: number | null;
}

export interface WifiInfo {
  connected: boolean;
  ssid: string | null;
  phy: string | null;
  band: "2.4" | "5" | "6" | null;
  signalQuality: number | null;
  rssiDbm: number | null;
  rxRateMbps: number | null;
  txRateMbps: number | null;
}

export interface BrowserStatus {
  key: string;
  name: string;
  /** The browser is installed on this PC. */
  detected: boolean;
  registered: boolean;
  extensionsUrl: string;
}

export interface ExtensionStatus {
  installed: boolean;
  connected: boolean;
  lastSeenMs: number | null;
  lastExtensionId: string | null;
  extensionDir: string;
  firefoxDir?: string;
  manifestPath: string;
  extensionId: string;
  customExtensionIds: string[];
  hostName: string;
  browsers: BrowserStatus[];
}
