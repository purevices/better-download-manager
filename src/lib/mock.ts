// In-browser mock engine so the UI can be developed and previewed without the Rust backend.
// It simulates IDM-style dynamic segmentation so the Progress / Connections tabs look alive.

import type { EngineApi } from "./api";
import type {
  Category,
  Connection,
  Download,
  DownloadDetail,
  EngineEvent,
  ExtensionStatus,
  ProgressUpdate,
  Segment,
  Settings,
} from "./types";
import { categoryFromName } from "./format";

const MB = 1024 * 1024;
const GB = 1024 * MB;

interface SimSegment extends Segment {
  conn: number | null;
}
interface Sim {
  d: Download;
  segments: SimSegment[];
  target: number; // bytes/sec this download "wants"
  ip: string;
  ewma: number;
}

const now = Date.now();
const day = 86_400_000;

function mk(partial: Partial<Download> & Pick<Download, "fileName">): Download {
  return {
    id: crypto.randomUUID(),
    url: `https://cdn.example.net/files/${encodeURIComponent(partial.fileName)}`,
    finalUrl: null,
    saveDir: "C:\\Users\\you\\Downloads",
    totalBytes: null,
    downloadedBytes: 0,
    status: "queued",
    error: null,
    httpStatus: null,
    speedBps: 0,
    etaSecs: null,
    connections: 0,
    resumable: true,
    priority: "normal",
    category: categoryFromName(partial.fileName),
    addedAt: now,
    completedAt: null,
    webPage: null,
    ...partial,
  };
}

function initialSegments(total: number | null, done: number): SimSegment[] {
  if (!total) return [{ index: 0, start: 0, end: 0, downloaded: done, state: "idle", speedBps: 0, conn: null }];
  return [{ index: 0, start: 0, end: total - 1, downloaded: done, state: "idle", speedBps: 0, conn: null }];
}

export function createMockApi(): EngineApi {
  let settings: Settings = {
    downloadDir: "C:\\Users\\you\\Downloads",
    maxConcurrent: 3,
    maxConnectionsPerDownload: 8,
    speedLimitEnabled: false,
    speedLimitBps: 20 * MB,
    speedMode: "high",
    preventSleep: true,
    startWithWindows: false,
    checkUpdates: false,
    closeToTray: true,
    notifications: true,
    monitorClipboard: false,
    maxRetries: 6,
    categoryDirs: {},
    schedule: null,
    allowTorrents: false,
    seedTorrents: false,
    torrentUploadBps: null,
    mediaHeight: null,
  };

  const seed: Download[] = [
    mk({
      fileName: "ubuntu-26.04-desktop-amd64.iso",
      totalBytes: Math.round(6.2 * GB),
      downloadedBytes: Math.round(0.41 * GB),
      status: "downloading",
      priority: "high",
      addedAt: now - 4 * 60_000,
      webPage: "https://ubuntu.com/download/desktop",
    }),
    mk({
      fileName: "Blender-5.1-windows-x64.msi",
      totalBytes: Math.round(412 * MB),
      downloadedBytes: Math.round(188 * MB),
      status: "downloading",
      addedAt: now - 2 * 60_000,
      webPage: "https://www.blender.org/download/",
    }),
    mk({
      fileName: "ChessHv3-main.zip",
      totalBytes: Math.round(87.1 * MB),
      downloadedBytes: Math.round(87.1 * MB),
      status: "completed",
      addedAt: now - 50 * day,
      completedAt: now - 50 * day + 30_000,
      webPage: "https://github.com/",
    }),
    mk({
      fileName: "Melty-Setup-1.0.182.exe",
      totalBytes: Math.round(99.7 * MB),
      downloadedBytes: Math.round(31.4 * MB),
      status: "needs_refresh",
      error: "Link expired (HTTP 403)",
      httpStatus: 403,
      addedAt: now - 3 * day,
    }),
    mk({ fileName: "downloads.php", status: "error", error: "HTTP 404 Not Found", httpStatus: 404, resumable: false, addedAt: now - 5 * day }),
    mk({
      fileName: "game_Screenshot_20261021-134014.jpg",
      totalBytes: 717 * 1024,
      downloadedBytes: 0,
      status: "paused",
      addedAt: now - 7 * day,
    }),
    mk({
      fileName: "Lecture-12-Distributed-Systems.mp4",
      totalBytes: Math.round(1.38 * GB),
      downloadedBytes: 0,
      status: "queued",
      addedAt: now - 60_000,
    }),
    mk({
      fileName: "annual-report-2026.pdf",
      totalBytes: Math.round(8.4 * MB),
      downloadedBytes: Math.round(8.4 * MB),
      status: "completed",
      addedAt: now - 1 * day,
      completedAt: now - 1 * day + 4000,
    }),
    mk({
      fileName: "lofi-mix-vol3.flac",
      totalBytes: Math.round(612 * MB),
      downloadedBytes: Math.round(612 * MB),
      status: "completed",
      addedAt: now - 2 * day,
      completedAt: now - 2 * day + 60_000,
    }),
  ];

  const sims = new Map<string, Sim>();
  for (const d of seed) {
    sims.set(d.id, {
      d,
      segments: initialSegments(d.totalBytes, d.downloadedBytes),
      target: (8 + Math.random() * 40) * MB,
      ip: `104.18.${Math.floor(Math.random() * 255)}.${Math.floor(Math.random() * 255)}`,
      ewma: 0,
    });
  }

  const listeners = new Set<(e: EngineEvent) => void>();
  const emit = (e: EngineEvent) => listeners.forEach((l) => l(e));
  const snapshot = (): Download[] => [...sims.values()].map((s) => ({ ...s.d }));
  let globalUp = 0;

  // ---- segmentation simulation -------------------------------------------------
  function remainingOf(s: SimSegment) {
    return s.end - s.start + 1 - s.downloaded;
  }

  function ensureConnections(sim: Sim) {
    const d = sim.d;
    if (!d.totalBytes) return;
    const want = Math.min(settings.maxConnectionsPerDownload, 8);
    let active = sim.segments.filter((s) => s.state === "active").length;
    // give idle, unfinished segments a connection first
    for (const s of sim.segments) {
      if (active >= want) break;
      if (s.state !== "done" && s.state !== "active" && remainingOf(s) > 0) {
        s.state = "active";
        s.conn = s.index;
        active++;
      }
    }
    // then split the largest remaining segment (IDM-style) while connections are free
    while (active < want) {
      const victim = sim.segments
        .filter((s) => s.state === "active")
        .sort((a, b) => remainingOf(b) - remainingOf(a))[0];
      if (!victim || remainingOf(victim) < 4 * MB) break;
      const cut = victim.start + victim.downloaded + Math.floor(remainingOf(victim) / 2);
      const seg: SimSegment = {
        index: sim.segments.length,
        start: cut,
        end: victim.end,
        downloaded: 0,
        state: "active",
        speedBps: 0,
        conn: sim.segments.length,
      };
      victim.end = cut - 1;
      sim.segments.push(seg);
      sim.segments.sort((a, b) => a.start - b.start);
      active++;
    }
  }

  function stopSim(sim: Sim) {
    for (const s of sim.segments) {
      if (s.state === "active") s.state = "idle";
      s.speedBps = 0;
      s.conn = null;
    }
    sim.d.speedBps = 0;
    sim.d.etaSecs = null;
    sim.d.connections = 0;
    sim.ewma = 0;
  }

  function schedule() {
    const running = [...sims.values()].filter((s) => s.d.status === "downloading").length;
    let slots = settings.maxConcurrent - running;
    const queued = [...sims.values()]
      .filter((s) => s.d.status === "queued")
      .sort((a, b) => prio(b.d.priority) - prio(a.d.priority) || a.d.addedAt - b.d.addedAt);
    for (const s of queued) {
      if (slots <= 0) break;
      s.d.status = "downloading";
      emit({ type: "updated", download: { ...s.d } });
      slots--;
    }
  }
  const prio = (p: string) => (p === "high" ? 2 : p === "normal" ? 1 : 0);

  const TICK = 100;
  setInterval(() => {
    schedule();
    const updates: ProgressUpdate[] = [];
    let globalDown = 0;
    const limit = settings.speedLimitEnabled && settings.speedLimitBps ? settings.speedLimitBps : Infinity;
    const modeFactor = settings.speedMode === "low" ? 0.25 : settings.speedMode === "medium" ? 0.6 : 1;
    const active = [...sims.values()].filter((s) => s.d.status === "downloading");
    const share = limit / Math.max(1, active.length);

    for (const sim of active) {
      const d = sim.d;
      ensureConnections(sim);
      const actSegs = sim.segments.filter((s) => s.state === "active");
      const wobble = 0.75 + Math.random() * 0.5;
      const rate = Math.min(sim.target * wobble * modeFactor, share, sim.d.speedLimitBps ?? Infinity);
      const perConn = rate / Math.max(1, actSegs.length);
      let got = 0;
      for (const s of actSegs) {
        const r = perConn * (0.6 + Math.random() * 0.8);
        const bytes = Math.min(remainingOf(s), Math.round((r * TICK) / 1000));
        s.downloaded += bytes;
        s.speedBps = s.speedBps * 0.7 + r * 0.3;
        got += bytes;
        if (remainingOf(s) <= 0) {
          s.state = "done";
          s.speedBps = 0;
          s.conn = null;
        }
      }
      d.downloadedBytes = Math.min(d.totalBytes ?? Infinity, d.downloadedBytes + got);
      const inst = (got * 1000) / TICK;
      sim.ewma = sim.ewma === 0 ? inst : sim.ewma * 0.85 + inst * 0.15;
      d.speedBps = Math.round(sim.ewma);
      d.connections = sim.segments.filter((s) => s.state === "active").length;
      d.etaSecs = d.totalBytes && d.speedBps > 0 ? Math.round((d.totalBytes - d.downloadedBytes) / d.speedBps) : null;
      globalDown += d.speedBps;

      if (d.totalBytes && d.downloadedBytes >= d.totalBytes) {
        d.status = "completed";
        d.completedAt = Date.now();
        stopSim(sim);
        emit({ type: "updated", download: { ...d } });
      }
      updates.push({
        id: d.id,
        downloadedBytes: d.downloadedBytes,
        totalBytes: d.totalBytes,
        speedBps: d.speedBps,
        etaSecs: d.etaSecs,
        connections: d.connections,
        status: d.status,
      });
    }
    globalUp = globalUp * 0.9;
    emit({ type: "progress", updates, globalDownBps: globalDown, globalUpBps: Math.round(globalUp) });
  }, TICK);

  const get = (id: string) => {
    const s = sims.get(id);
    if (!s) throw new Error("Download not found");
    return s;
  };
  const delay = (ms: number) => new Promise((r) => setTimeout(r, ms));

  return {
    isNative: false,
    async subscribe(onEvent) {
      listeners.add(onEvent);
      onEvent({ type: "snapshot", downloads: snapshot() });
      return () => listeners.delete(onEvent);
    },
    async probeUrl(url) {
      await delay(450 + Math.random() * 400);
      let name = "download";
      try {
        const u = new URL(url);
        name = decodeURIComponent(u.pathname.split("/").filter(Boolean).pop() || u.hostname);
      } catch {
        throw new Error("That doesn't look like a valid URL");
      }
      const category: Category = categoryFromName(name);
      const sizes: Record<Category, number> = {
        video: 1.6 * GB,
        audio: 48 * MB,
        archive: 740 * MB,
        program: 215 * MB,
        document: 3.2 * MB,
        image: 2.4 * MB,
        other: 120 * MB,
      };
      return {
        url,
        finalUrl: url,
        fileName: name,
        totalBytes: Math.round(sizes[category] * (0.5 + Math.random())),
        resumable: true,
        mime: null,
        category,
      };
    },
    async addDownload(req) {
      const probe = await this.probeUrl(req.url);
      const d = mk({
        kind: req.kind || "http",
        url: req.url,
        fileName: req.kind === "media" ? (req.fileName || "Video") + ".mkv" : req.fileName || probe.fileName,
        saveDir: req.saveDir || settings.categoryDirs[probe.category] || settings.downloadDir,
        speedLimitBps: req.speedLimitBps,
        expectedChecksum: req.expectedChecksum,
        totalBytes: probe.totalBytes,
        status: req.startPaused ? "paused" : "queued",
        priority: req.priority,
        addedAt: Date.now(),
        webPage: req.referrer,
      });
      sims.set(d.id, {
        d,
        segments: initialSegments(d.totalBytes, 0),
        target: (10 + Math.random() * 45) * MB,
        ip: `151.101.${Math.floor(Math.random() * 255)}.${Math.floor(Math.random() * 255)}`,
        ewma: 0,
      });
      emit({ type: "added", download: { ...d } });
      return { ...d };
    },
    async pause(id) {
      const s = get(id);
      if (s.d.status === "completed") return;
      stopSim(s);
      s.d.status = "paused";
      emit({ type: "updated", download: { ...s.d } });
    },
    async resume(id) {
      const s = get(id);
      if (s.d.status === "completed") return;
      if (s.d.status === "error" && !s.d.totalBytes) {
        await delay(400);
        emit({ type: "updated", download: { ...s.d } });
        throw new Error("Server still returns HTTP 404");
      }
      if (s.d.status === "needs_refresh") throw new Error("This link expired. Paste a fresh link to continue.");
      s.d.status = "queued";
      s.d.error = null;
      emit({ type: "updated", download: { ...s.d } });
    },
    async remove(id) {
      sims.delete(id);
      emit({ type: "removed", id });
    },
    async refreshUrl(id, url) {
      const s = get(id);
      await delay(500);
      s.d.url = url;
      s.d.status = "queued";
      s.d.error = null;
      s.d.httpStatus = null;
      emit({ type: "updated", download: { ...s.d } });
    },
    async pauseAll() {
      for (const s of sims.values()) {
        if (s.d.status === "downloading" || s.d.status === "queued") {
          stopSim(s);
          s.d.status = "paused";
          emit({ type: "updated", download: { ...s.d } });
        }
      }
    },
    async resumeAll() {
      for (const s of sims.values()) {
        if (s.d.status === "paused") {
          s.d.status = "queued";
          emit({ type: "updated", download: { ...s.d } });
        }
      }
    },
    async setFileLimit(id, rate) {
      const sim = get(id);
      sim.d.speedLimitBps = rate;
      emit({ type: "updated", download: { ...sim.d } });
    },
    async verifyDownload() {
      throw new Error("Local file verification requires the desktop app.");
    },
    async setPriority(id, priority) {
      const s = get(id);
      s.d.priority = priority;
      emit({ type: "updated", download: { ...s.d } });
    },
    async getDetail(id): Promise<DownloadDetail> {
      const s = get(id);
      const host = (() => {
        try {
          return new URL(s.d.url).hostname;
        } catch {
          return "unknown";
        }
      })();
      const connections: Connection[] = s.segments
        .filter((seg) => seg.state === "active")
        .map((seg) => ({
          id: seg.conn ?? seg.index,
          host,
          remoteAddr: `${s.ip}:443`,
          speedBps: Math.round(seg.speedBps),
          bytes: seg.downloaded,
          state: "active",
        }));
      return {
        download: { ...s.d },
        segments: s.segments.map(({ conn: _c, ...rest }) => ({ ...rest, speedBps: Math.round(rest.speedBps) })),
        connections,
      };
    },
    async openFile() {},
    async showInFolder() {},
    async getSettings() {
      return { ...settings };
    },
    async updateSettings(next) {
      settings = { ...next };
      return { ...settings };
    },
    async getWifiInfo() {
      return {
        connected: true,
        ssid: "Home-6E",
        phy: "Wi-Fi 6E",
        band: "6",
        signalQuality: 82,
        rssiDbm: -59,
        rxRateMbps: 1201,
        txRateMbps: 960,
      };
    },
    async getToolStatus() { return { ytDlp: true, ffmpeg: true, torrents: true }; },
    async pickTorrent() { return null; },
    async pickFolder(current) {
      return current ?? settings.downloadDir;
    },
    async getExtensionStatus() {
      return extStatus();
    },
    async setupExtension() {
      await sleep(700);
      ext.installed = true;
      // Pretend the user loads the extension a few seconds later.
      setTimeout(() => (ext.connectedAt = Date.now()), 5000);
      return extStatus();
    },
    async removeExtensionRegistration() {
      ext.installed = false;
      ext.connectedAt = null;
      return extStatus();
    },
    async openExtensionFolder() {},
    async openBrowserExtensionsPage() {},
  };
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

// Preview hook: ?ext=installed|connected starts the setup sheet part-way through.
const extParam = new URLSearchParams(globalThis.location?.search ?? "").get("ext");
const ext: { installed: boolean; connectedAt: number | null } = {
  installed: extParam === "installed" || extParam === "connected",
  connectedAt: extParam === "connected" ? Date.now() : null,
};

function extStatus(): ExtensionStatus {
  const browsers: [string, string, boolean][] = [
    ["chrome", "Chrome", true],
    ["edge", "Edge", true],
    ["brave", "Brave", false],
    ["vivaldi", "Vivaldi", false],
    ["opera", "Opera", false],
  ];
  return {
    installed: ext.installed,
    connected: ext.installed && ext.connectedAt != null,
    lastSeenMs: ext.connectedAt,
    lastExtensionId: ext.connectedAt ? "obiabnhgpjjgdpiihpedpiedoockglmi" : null,
    extensionDir: "C:\\Users\\you\\AppData\\Roaming\\dev.bdm.app\\extension",
    manifestPath: "C:\\Users\\you\\AppData\\Roaming\\dev.bdm.app\\native-host\\dev.bdm.app.json",
    extensionId: "obiabnhgpjjgdpiihpedpiedoockglmi",
    customExtensionIds: [],
    hostName: "dev.bdm.app",
    browsers: browsers.map(([key, name, detected]) => ({
      key,
      name,
      detected,
      registered: ext.installed,
      extensionsUrl: `${key}://extensions`,
    })),
  };
}
