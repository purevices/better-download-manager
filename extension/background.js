// Better Download Manager — MV3 Service Worker
// Uses Chrome Native Messaging (no open localhost ports) to talk to the desktop app.

const HOST_NAME = "dev.bdm.app";
const DEFAULT_SETTINGS = {
  autoCapture: true,
  forwardCookies: true,
  minSizeBytes: 0, // 0 = capture all downloads
  fallbackToBrowser: true,
  showNotifications: true,
  excludedDomains: [],
};

const SKIP_SCHEMES = /^(data|blob|chrome|chrome-extension|edge|brave|about|file|javascript|view-source):/i;
const MENU_LINK = "bdm-download-link";
const MENU_PAGE = "bdm-download-media";

let port = null;
let portConnected = false;
let hostError = null;
let pending = new Map();
let reqSeq = 1;
let reconnectTimer = null;
let cachedState = {
  appRunning: false,
  downloads: [],
  globalDownBps: 0,
  settings: null,
  lastSync: 0,
};
let settingsCache = { ...DEFAULT_SETTINGS };
// Resolves once saved settings are loaded; listeners that fire on wake await it.
let settingsReady = null;
let recentRefreshMap = new Map(); // downloadId -> pending refresh match metadata

// ── Settings ────────────────────────────────────────────────────────────────

async function loadSettings() {
  try {
    const stored = await chrome.storage.local.get("bdmCaptureSettings");
    settingsCache = { ...DEFAULT_SETTINGS, ...(stored.bdmCaptureSettings || {}) };
  } catch {
    settingsCache = { ...DEFAULT_SETTINGS };
  }
  return settingsCache;
}

async function saveSettings(patch) {
  settingsCache = { ...settingsCache, ...patch };
  await chrome.storage.local.set({ bdmCaptureSettings: settingsCache });
  updateBadge();
  return settingsCache;
}

settingsReady = loadSettings();

// ── Native Messaging ────────────────────────────────────────────────────────

function ensurePort() {
  if (port) return port;
  try {
    port = chrome.runtime.connectNative(HOST_NAME);
    portConnected = true;
    hostError = null;

    port.onMessage.addListener((msg) => {
      if (msg && msg.id && pending.has(msg.id)) {
        const entry = pending.get(msg.id);
        pending.delete(msg.id);
        clearTimeout(entry.timer);
        if (msg.ok) entry.resolve(msg.data ?? null);
        else entry.reject(new Error(msg.error || "Native host error"));
      }
    });

    port.onDisconnect.addListener(() => {
      const err = chrome.runtime.lastError?.message || null;
      port = null;
      portConnected = false;
      hostError = err || "Disconnected from Better Download Manager host.";
      cachedState.appRunning = false;
      for (const [, entry] of pending) {
        clearTimeout(entry.timer);
        entry.reject(new Error(hostError));
      }
      pending.clear();
      updateBadge();
      scheduleReconnect();
    });

    return port;
  } catch (e) {
    port = null;
    portConnected = false;
    hostError = String(e?.message || e);
    scheduleReconnect();
    return null;
  }
}

function scheduleReconnect() {
  if (reconnectTimer) return;
  reconnectTimer = setTimeout(() => {
    reconnectTimer = null;
    // Only reconnect lazily via alarms or user actions when idle.
  }, 5000);
}

function sendNative(op, payload = null, timeoutMs = 8000) {
  return new Promise((resolve, reject) => {
    const p = ensurePort();
    if (!p) {
      reject(new Error(hostError || "Native host is not installed."));
      return;
    }
    const id = reqSeq++;
    const timer = setTimeout(() => {
      if (pending.has(id)) {
        pending.delete(id);
        reject(new Error("Request timed out waiting for desktop app."));
      }
    }, timeoutMs);
    pending.set(id, { resolve, reject, timer });
    try {
      p.postMessage({
        id,
        op,
        extensionId: chrome.runtime.id,
        payload,
      });
    } catch (e) {
      clearTimeout(timer);
      pending.delete(id);
      reject(new Error(String(e?.message || e)));
    }
  });
}

async function syncState() {
  try {
    const data = await sendNative("get_state", null, 3500);
    if (data) {
      cachedState = {
        appRunning: Boolean(data.appRunning),
        downloads: Array.isArray(data.downloads) ? data.downloads : [],
        globalDownBps: Number(data.globalDownBps || 0),
        settings: data.settings || null,
        lastSync: Date.now(),
      };
      hostError = null;
    }
  } catch (e) {
    cachedState.appRunning = false;
    hostError = String(e?.message || e);
  }
  updateBadge();
  return cachedState;
}

// ── Helpers ─────────────────────────────────────────────────────────────────

function isExcludedUrl(rawUrl) {
  if (!rawUrl || SKIP_SCHEMES.test(rawUrl)) return true;
  let parsed;
  try {
    parsed = new URL(rawUrl);
  } catch {
    return true;
  }
  if (parsed.protocol !== "http:" && parsed.protocol !== "https:") return true;
  const host = parsed.hostname.toLowerCase();
  return (settingsCache.excludedDomains || []).some((d) => {
    const clean = String(d || "").trim().toLowerCase().replace(/^\.+/, "");
    return clean && (host === clean || host.endsWith("." + clean));
  });
}

function baseFileName(filePath) {
  if (!filePath) return null;
  const parts = filePath.split(/[\\/]/);
  const name = parts[parts.length - 1];
  return name && name.trim() ? name.trim() : null;
}

async function gatherCookies(urls) {
  if (!settingsCache.forwardCookies) return null;
  const map = new Map();
  for (const raw of urls) {
    if (!raw || !/^https?:/i.test(raw)) continue;
    try {
      const list = await chrome.cookies.getAll({ url: raw });
      for (const c of list) {
        if (c.name && !map.has(c.name)) {
          map.set(c.name, `${c.name}=${c.value}`);
        }
      }
    } catch {
      // Cookie access may fail on restricted URLs.
    }
  }
  if (!map.size) return null;
  return Array.from(map.values()).join("; ");
}

function notify(title, message) {
  if (!settingsCache.showNotifications) return;
  try {
    chrome.notifications.create({
      type: "basic",
      iconUrl: chrome.runtime.getURL("icons/icon128.png"),
      title,
      message,
      silent: true,
    });
  } catch {
    // Ignore notification errors.
  }
}

function updateBadge() {
  if (!settingsCache.autoCapture) {
    chrome.action.setBadgeText({ text: "OFF" });
    chrome.action.setBadgeBackgroundColor({ color: "#27272B" });
    chrome.action.setBadgeTextColor?.({ color: "#A1A1AA" });
    return;
  }
  const activeCount = (cachedState.downloads || []).filter(
    (d) => d.status === "downloading" || d.status === "queued" || d.status === "probing"
  ).length;
  if (activeCount > 0) {
    chrome.action.setBadgeText({ text: String(activeCount > 99 ? "99+" : activeCount) });
    chrome.action.setBadgeBackgroundColor({ color: "#FAFAFA" });
    chrome.action.setBadgeTextColor?.({ color: "#0A0A0B" });
  } else {
    chrome.action.setBadgeText({ text: "" });
  }
}

function findRefreshCandidate(url, fileName) {
  const list = cachedState.downloads || [];
  let host = "";
  try {
    host = new URL(url).hostname.toLowerCase();
  } catch {
    host = "";
  }
  const lowerName = (fileName || "").toLowerCase();

  // Explicit user-initiated refresh takes precedence.
  for (const [id, info] of recentRefreshMap) {
    if (Date.now() - info.ts > 5 * 60_000) {
      recentRefreshMap.delete(id);
      continue;
    }
    if ((host && info.host === host) || (lowerName && info.fileName === lowerName)) {
      recentRefreshMap.delete(id);
      return id;
    }
  }

  // Otherwise match an expired download with same filename & host.
  if (lowerName && host) {
    const match = list.find((d) => {
      if (d.status !== "needs_refresh") return false;
      try {
        return d.fileName.toLowerCase() === lowerName && new URL(d.url).hostname.toLowerCase() === host;
      } catch {
        return false;
      }
    });
    if (match) return match.id;
  }
  return null;
}

async function buildCapturePayload({ url, finalUrl, fileName, referrer, mime, totalBytes, refreshId }) {
  const cookies = await gatherCookies([finalUrl, url].filter(Boolean));
  const payload = {
    url,
    finalUrl: finalUrl || null,
    fileName: fileName || null,
    referrer: referrer || null,
    mime: mime || null,
    totalBytes: typeof totalBytes === "number" && totalBytes > 0 ? totalBytes : null,
    userAgent: navigator.userAgent || null,
    cookies,
    refreshId: refreshId || null,
  };
  return payload;
}

async function captureAndSend(details, { silentIfOffline = false } = {}) {
  const payload = await buildCapturePayload(details);
  const res = await sendNative("capture_download", payload, 12000);
  if (res && res.download) {
    // Optimistically reflect in cache.
    const next = (cachedState.downloads || []).filter((d) => d.id !== res.download.id);
    next.unshift(res.download);
    cachedState.downloads = next;
    cachedState.appRunning = true;
    updateBadge();
    if (!silentIfOffline) {
      notify(
        res.refreshed ? "Link refreshed" : "Added to Better Download Manager",
        res.download.fileName || details.fileName || "Download started"
      );
    }
  }
  return res;
}

// ── Download Interception ───────────────────────────────────────────────────

const handledIds = new Set();

chrome.downloads.onDeterminingFilename.addListener((item, suggest) => {
  // Always keep suggest safe if we don't take over.
  const finalize = () => {
    try {
      suggest();
    } catch {
      // Already called or download canceled.
    }
  };

  // A download can wake the service worker; decide only once the user's saved
  // capture settings are loaded, not on the defaults.
  (async () => {
    await settingsReady;

    if (!settingsCache.autoCapture || handledIds.has(item.id)) {
      finalize();
      return;
    }

    const targetUrl = item.finalUrl || item.url;
    if (isExcludedUrl(targetUrl)) {
      finalize();
      return;
    }

    // Skip already-known tiny files if a min size threshold is configured.
    const minBytes = Number(settingsCache.minSizeBytes || 0);
    if (minBytes > 0 && item.totalBytes > 0 && item.totalBytes < minBytes) {
      finalize();
      return;
    }

    handledIds.add(item.id);
    // Keep set bounded.
    if (handledIds.size > 500) {
      const first = handledIds.values().next().value;
      handledIds.delete(first);
    }

    const fileName = baseFileName(item.filename);
    const refreshId = findRefreshCandidate(targetUrl, fileName);

    try {
      // Keep the browser copy paused while checking with the app so we don't waste bandwidth.
      try {
        await chrome.downloads.pause(item.id);
      } catch {
        // Ignore if not pausable yet.
      }

      const res = await captureAndSend({
        url: item.url,
        finalUrl: item.finalUrl || null,
        fileName,
        referrer: item.referrer || null,
        mime: item.mime || null,
        totalBytes: item.totalBytes > 0 ? item.totalBytes : null,
        refreshId,
      });

      if (res && res.download) {
        try {
          await chrome.downloads.cancel(item.id);
        } catch {
          // May already be gone.
        }
        try {
          await chrome.downloads.erase({ id: item.id });
        } catch {
          // Ignore erase failures.
        }
        finalize();
        return;
      }
      throw new Error("Desktop app did not accept the download.");
    } catch (e) {
      if (settingsCache.fallbackToBrowser) {
        try {
          await chrome.downloads.resume(item.id);
        } catch {
          // Ignore.
        }
      } else {
        notify("Capture failed", String(e?.message || e));
      }
      finalize();
    }
  })();

  return true;
});

// ── Context Menus ───────────────────────────────────────────────────────────

function setupContextMenus() {
  chrome.contextMenus.removeAll(() => {
    chrome.contextMenus.create({
      id: MENU_LINK,
      title: "Download with Better Download Manager",
      contexts: ["link"],
    });
    chrome.contextMenus.create({
      id: MENU_PAGE,
      title: "Download media with Better Download Manager",
      contexts: ["image", "video", "audio"],
    });
  });
}

chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  const url = info.linkUrl || info.srcUrl;
  if (!url || SKIP_SCHEMES.test(url)) return;
  try {
    await captureAndSend({
      url,
      finalUrl: null,
      fileName: null,
      referrer: info.pageUrl || tab?.url || null,
      mime: null,
      totalBytes: null,
    });
  } catch (e) {
    notify("Could not add download", String(e?.message || e));
  }
});

// ── Popup / Message Bridge ──────────────────────────────────────────────────

chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  (async () => {
    await loadSettings();
    switch (msg?.type) {
      case "get_popup_state": {
        await syncState();
        let activeTabUrl = null;
        try {
          const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
          activeTabUrl = tab?.url && /^https?:/i.test(tab.url) ? tab.url : null;
        } catch {
          activeTabUrl = null;
        }
        return {
          ok: true,
          extensionId: chrome.runtime.id,
          hostConnected: portConnected,
          hostError,
          captureSettings: settingsCache,
          activeTabUrl,
          ...cachedState,
        };
      }
      case "poll_state": {
        await syncState();
        return {
          ok: true,
          hostConnected: portConnected,
          hostError,
          ...cachedState,
        };
      }
      case "add_url": {
        const url = String(msg.url || "").trim();
        if (!/^https?:\/\//i.test(url)) throw new Error("Enter a valid http:// or https:// link.");
        const res = await captureAndSend({
          url,
          finalUrl: null,
          fileName: msg.fileName || null,
          referrer: msg.referrer || null,
          mime: null,
          totalBytes: null,
          refreshId: msg.refreshId || null,
        });
        return { ok: true, data: res };
      }
      case "start_refresh": {
        const d = (cachedState.downloads || []).find((x) => x.id === msg.id);
        if (d) {
          let host = "";
          try {
            host = new URL(d.url).hostname.toLowerCase();
          } catch {
            host = "";
          }
          recentRefreshMap.set(d.id, {
            host,
            fileName: d.fileName.toLowerCase(),
            ts: Date.now(),
          });
          const target = d.webPage || d.url;
          if (target && /^https?:/i.test(target)) {
            await chrome.tabs.create({ url: target });
          }
        }
        return { ok: true };
      }
      case "pause":
        await sendNative("pause", { id: msg.id });
        await syncState();
        return { ok: true };
      case "resume":
        await sendNative("resume", { id: msg.id });
        await syncState();
        return { ok: true };
      case "pause_all":
        await sendNative("pause_all");
        await syncState();
        return { ok: true };
      case "resume_all":
        await sendNative("resume_all");
        await syncState();
        return { ok: true };
      case "remove":
        await sendNative("remove", { id: msg.id, deleteFile: Boolean(msg.deleteFile) });
        await syncState();
        return { ok: true };
      case "open_file":
        await sendNative("open_file", { id: msg.id });
        return { ok: true };
      case "show_in_folder":
        await sendNative("show_in_folder", { id: msg.id });
        return { ok: true };
      case "set_speed_mode":
        await sendNative("set_speed_mode", { mode: msg.mode });
        await syncState();
        return { ok: true };
      case "open_app":
        await sendNative("open_app", null, 10000);
        await syncState();
        return { ok: true };
      case "ping": {
        const res = await sendNative("ping", null, 4000);
        await syncState();
        return { ok: true, data: res };
      }
      case "update_capture_settings": {
        const next = await saveSettings(msg.patch || {});
        return { ok: true, captureSettings: next };
      }
      default:
        return { ok: false, error: "Unknown message type" };
    }
  })()
    .then(sendResponse)
    .catch((e) => sendResponse({ ok: false, error: String(e?.message || e) }));
  return true;
});

// ── Lifecycle ───────────────────────────────────────────────────────────────

chrome.runtime.onInstalled.addListener(async () => {
  await loadSettings();
  setupContextMenus();
  chrome.alarms.create("bdm-keepalive", { periodInMinutes: 0.5 });
  await syncState();
});

chrome.runtime.onStartup.addListener(async () => {
  await loadSettings();
  setupContextMenus();
  chrome.alarms.create("bdm-keepalive", { periodInMinutes: 0.5 });
  await syncState();
});

chrome.alarms.onAlarm.addListener((alarm) => {
  if (alarm.name === "bdm-keepalive") {
    syncState();
  }
});

// Initial hydrate when the service worker wakes up.
settingsReady.then(() => {
  syncState();
});
