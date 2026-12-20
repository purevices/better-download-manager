import type {
  AddDownloadRequest,
  Download,
  DownloadDetail,
  EngineEvent,
  ExtensionStatus,
  Priority,
  ProbeResult,
  Settings,
  WifiInfo,
  ToolStatus,
} from "./types";

/** Everything the UI needs from the engine. Implemented by Tauri IPC or the in-browser mock. */
export interface EngineApi {
  readonly isNative: boolean;
  subscribe(onEvent: (e: EngineEvent) => void): Promise<() => void>;
  probeUrl(url: string, headers?: Record<string, string> | null): Promise<ProbeResult>;
  addDownload(request: AddDownloadRequest): Promise<Download>;
  pause(id: string): Promise<void>;
  resume(id: string): Promise<void>;
  remove(id: string, deleteFile: boolean): Promise<void>;
  refreshUrl(id: string, url: string): Promise<void>;
  pauseAll(): Promise<void>;
  resumeAll(): Promise<void>;
  setFileLimit(id: string, rate: number | null): Promise<void>;
  verifyDownload(id: string, expected: string): Promise<string>;
  setPriority(id: string, priority: Priority): Promise<void>;
  getDetail(id: string): Promise<DownloadDetail>;
  openFile(id: string): Promise<void>;
  showInFolder(id: string): Promise<void>;
  getSettings(): Promise<Settings>;
  updateSettings(settings: Settings): Promise<Settings>;
  getWifiInfo(): Promise<WifiInfo | null>;
  getExtensionStatus(): Promise<ExtensionStatus>;
  setupExtension(customExtensionIds?: string[] | null): Promise<ExtensionStatus>;
  removeExtensionRegistration(): Promise<ExtensionStatus>;
  openExtensionFolder(firefox?: boolean): Promise<void>;
  openBrowserExtensionsPage(browser: string): Promise<void>;
  getToolStatus(): Promise<ToolStatus>;
  pickTorrent(): Promise<string | null>;
  pickFolder(current?: string): Promise<string | null>;
}

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

async function createTauriApi(): Promise<EngineApi> {
  const { invoke, Channel } = await import("@tauri-apps/api/core");
  return {
    isNative: true,
    async subscribe(onEvent) {
      let active = true;
      const channel = new Channel<EngineEvent>();
      channel.onmessage = (msg) => {
        if (active) onEvent(msg);
      };
      await invoke("subscribe_events", { onEvent: channel });
      return () => {
        active = false;
      };
    },
    probeUrl: (url, headers = null) => invoke("probe_url", { url, headers }),
    addDownload: (request) => invoke("add_download", { request }),
    pause: (id) => invoke("pause_download", { id }),
    resume: (id) => invoke("resume_download", { id }),
    remove: (id, deleteFile) => invoke("remove_download", { id, deleteFile }),
    refreshUrl: (id, url) => invoke("refresh_url", { id, url }),
    pauseAll: () => invoke("pause_all"),
    resumeAll: () => invoke("resume_all"),
    setFileLimit: (id, rate) => invoke("set_file_limit", { id, rate }),
    verifyDownload: (id, expected) => invoke("verify_download", { id, expected }),
    setPriority: (id, priority) => invoke("set_priority", { id, priority }),
    getDetail: (id) => invoke("get_download_detail", { id }),
    openFile: (id) => invoke("open_file", { id }),
    showInFolder: (id) => invoke("show_in_folder", { id }),
    getSettings: () => invoke("get_settings"),
    updateSettings: (settings) => invoke("update_settings", { settings }),
    getWifiInfo: () => invoke("get_wifi_info"),
    getExtensionStatus: () => invoke("get_extension_status"),
    setupExtension: (customExtensionIds = null) => invoke("setup_extension", { customExtensionIds }),
    removeExtensionRegistration: () => invoke("remove_extension_registration"),
    openExtensionFolder: (firefox = false) => invoke("open_extension_folder", { firefox }),
    openBrowserExtensionsPage: (browser) => invoke("open_browser_extensions_page", { browser }),
    getToolStatus: () => invoke("get_tool_status"),
    async pickTorrent() {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const path = await open({ multiple: false, filters: [{ name: "BitTorrent", extensions: ["torrent"] }] });
      if (typeof path !== "string" || !/^[a-z]:[\\/]/i.test(path)) return null;
      const [drive, ...parts] = path.split(/[\\/]/);
      return "file:///" + drive + "/" + parts.map(encodeURIComponent).join("/");
    },
    async pickFolder(current) {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const res = await open({ directory: true, multiple: false, defaultPath: current });
      return typeof res === "string" ? res : null;
    },
  };
}

let apiPromise: Promise<EngineApi> | null = null;

export function getApi(): Promise<EngineApi> {
  if (!apiPromise) {
    apiPromise = isTauri
      ? createTauriApi()
      : import("./mock").then((m) => m.createMockApi());
  }
  return apiPromise;
}
