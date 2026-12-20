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
  fileTypes: [],
  excludedAddresses: [],
  captureViewable: true,
  trackForms: true,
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
    const stored = await (globalThis.browser || chrome).storage.local.get("bdmCaptureSettings");
    settingsCache = { ...DEFAULT_SETTINGS, ...(stored.bdmCaptureSettings || {}) };
  } catch {
    settingsCache = { ...DEFAULT_SETTINGS, autoCapture: false, forwardCookies: false };
  }
  return settingsCache;
}

async function saveSettings(patch) {
  settingsCache = { ...settingsCache, ...patch };
  await (globalThis.browser || chrome).storage.local.set({ bdmCaptureSettings: settingsCache });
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
  if (parsed.username || parsed.password) return true;
  if (settingsCache.excludedAddresses.some((rule) => glob(rule, rawUrl))) return true;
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

// Linear wildcard matching: literal text except for '*'. Do not construct
// unbounded regular expressions from a user's URL or filename pattern.
function glob(pattern, value) {
  const parts = pattern.trim().toLowerCase().split("*");
  const text = value.toLowerCase();
  if (parts.length === 1) return text === parts[0];
  const first = parts.shift(), last = parts.pop();
  if (!text.startsWith(first) || !text.endsWith(last)) return false;
  let offset = first.length;
  for (const part of parts) {
    const i = text.indexOf(part, offset);
    if (i === -1) return false;
    offset = i + part.length;
  }
  return offset <= text.length - last.length;
}

function allowsFile(item, target) {
  const name = baseFileName(item.filename) || baseFileName(new URL(target).pathname) || "";
  if (!settingsCache.captureViewable &&
      (/^(?:audio\/|video\/|application\/pdf)/i.test(item.mime || "") ||
       /\.(?:pdf|mp3|wav|ogg|mp4|webm|m4a|mov)$/i.test(name))) return false;
  return !settingsCache.fileTypes.length || settingsCache.fileTypes.some((rule) =>
    glob(rule.includes("*") ? rule : "*." + rule.replace(/^\./, ""), name));
}

function safeReferrer(raw, target) {
  if (!settingsCache.forwardCookies || !raw) return null;
  try {
    const url = new URL(raw);
    if (!/^https?:$/.test(url.protocol) || url.username || url.password) return null;
    if (url.protocol === "https:" && !target.startsWith("https:")) return null;
    url.hash = "";
    return url.origin === new URL(target).origin ? url.href : url.origin + "/";
  } catch {
    return null;
  }
}

async function gatherCookies(target, referrer, storeId) {
  if (!settingsCache.forwardCookies) return [];
  // Request cookies only for the URL the app will actually fetch. Never merge
  // cookies belonging to different redirect origins or private containers.
  const query = { url: target, ...(storeId ? { storeId } : {}) };
  const requests = [query];
  if (referrer && !globalThis.browser) {
    requests.push({ ...query, partitionKey: { topLevelSite: new URL(referrer).origin } });
  }
  const cookies = new Map();
  for (const request of requests) {
    try {
      for (const c of await (globalThis.browser || chrome).cookies.getAll(request)) {
        if (!c.name || (c.partitionKey && !request.partitionKey)) continue;
        if (c.sameSite === "strict" && referrer && new URL(referrer).hostname !== new URL(target).hostname) continue;
        const key = JSON.stringify([c.name, c.domain, c.path, c.partitionKey || null]);
        cookies.set(key, { name: c.name, value: c.value, domain: c.domain, path: c.path,
          secure: c.secure, hostOnly: c.hostOnly, expirationDate: c.expirationDate ?? null });
      }
    } catch {
      // Missing host permission or partition support: never broaden the query.
    }
  }
  return [...cookies.values()];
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
    if (host && info.host === host && lowerName && info.fileName === lowerName) {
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

async function buildCapturePayload({ url, finalUrl, fileName, referrer, mime, totalBytes, refreshId, storeId, media }) {
  const target = finalUrl || url;
  const referer = safeReferrer(referrer, target);
  const cookieJar = await gatherCookies(target, referer, storeId);
  const payload = {
    url,
    finalUrl: finalUrl || null,
    fileName: fileName || null,
    referrer: referer,
    mime: mime || null,
    totalBytes: typeof totalBytes === "number" && totalBytes > 0 ? totalBytes : null,
    userAgent: navigator.userAgent || null,
    cookieJar,
    media: media === true,
    refreshId: refreshId || null,
  };
  return payload;
}

async function captureAndSend(details, { silentIfOffline = false } = {}) {
  await settingsReady;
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
const bypasses = new Map();
const forms = new Map();
const downloadsApi = (globalThis.browser || chrome).downloads;

function urlKey(url) {
  return String(url || "").split("#", 1)[0];
}

function remember(map, url, ttl) {
  for (const [key, until] of map) if (until < Date.now()) map.delete(key);
  map.set(urlKey(url), Date.now() + ttl);
  if (map.size > 128) map.delete(map.keys().next().value);
}

function consume(map, url) {
  const key = urlKey(url);
  const until = map.get(key);
  map.delete(key);
  return until > Date.now();
}

// Only observe the method and URL of the response. A POST can charge a card
// or create an export: the browser owns that response, never replay the form.
chrome.webRequest.onHeadersReceived.addListener(({ method, url, incognito }) => {
  if (!incognito && method === "POST") remember(forms, url, 30000);
}, { urls: ["http://*/*", "https://*/*"] });

async function followForm(item) {
  const token = crypto.randomUUID();
  let first = true;
  for (;;) {
    const [row] = await downloadsApi.search({ id: item.id });
    if (!row) return;
    const done = row.state !== "in_progress";
    const payload = { token, name: baseFileName(row.filename) || "Browser download",
      received: Math.max(0, row.bytesReceived || 0), total: Math.max(0, row.totalBytes || 0),
      status: row.paused && !done ? "paused" : row.state };
    await sendNative(first ? "browser_start" : "browser_progress", payload, 12000);
    if (done) return;
    first = false;
    await new Promise((resolve) => setTimeout(resolve, 1000));
  }
}

async function intercept(item) {
  await settingsReady;
  if (!settingsCache.autoCapture || handledIds.has(item.id) || item.incognito || item.paused ||
      (item.state && item.state !== "in_progress")) return;
  const targetUrl = item.finalUrl || item.url;
  if (consume(bypasses, item.url) || consume(bypasses, targetUrl)) return;
  if (isExcludedUrl(targetUrl) || isExcludedUrl(item.url) ||
      (item.referrer && /^https?:/i.test(item.referrer) && isExcludedUrl(item.referrer)) ||
      !allowsFile(item, targetUrl)) return;
  const minBytes = Number(settingsCache.minSizeBytes || 0);
  if (minBytes > 0 && item.totalBytes > 0 && item.totalBytes < minBytes) return;

  handledIds.add(item.id);
  if (handledIds.size > 500) handledIds.delete(handledIds.values().next().value);
  if (consume(forms, targetUrl) || item.method === "POST") {
    if (settingsCache.trackForms) void followForm(item).catch(() => {});
    return;
  }
  const fileName = baseFileName(item.filename);
  const refreshId = findRefreshCandidate(targetUrl, fileName);
  let paused = false;
  try {
    try {
      await downloadsApi.pause(item.id);
      paused = true;
    } catch {
      // Firefox has no filename gate. Don't take over an unpausable transfer.
      if (!onDeterminingFilename) return;
    }
    const res = await captureAndSend({
      url: item.url, finalUrl: item.finalUrl || null, fileName, storeId: item.cookieStoreId,
      referrer: item.referrer || null, mime: item.mime || null,
      totalBytes: item.totalBytes > 0 ? item.totalBytes : null, refreshId,
    });
    if (!res?.download) throw new Error("Desktop app did not accept the download.");
    try {
      await downloadsApi.cancel(item.id);
      await downloadsApi.erase({ id: item.id });
    } catch {
      // Never erase a browser transfer if cancel failed.
    }
  } catch (e) {
    if (paused && settingsCache.fallbackToBrowser) {
      try { await downloadsApi.resume(item.id); } catch { /* already ended */ }
    } else {
      notify("Capture failed", String(e?.message || e));
    }
  }
}

// Chrome lets the service worker delay the filename decision. Firefox exposes onCreated.
const { onDeterminingFilename } = chrome.downloads;
if (onDeterminingFilename) {
  onDeterminingFilename.addListener((item, suggest) => {
    void intercept(item).catch(() => {}).finally(() => suggest());
    return true;
  });
} else {
  chrome.downloads.onCreated.addListener((item) => { void intercept(item).catch(() => {}); });
}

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
  if (!url || tab?.incognito || !/^https?:\/\//i.test(url)) return;
  try {
    await captureAndSend({
      url,
      finalUrl: null,
      fileName: null,
      referrer: info.pageUrl || tab?.url || null,
      storeId: tab?.cookieStoreId,
      mime: null,
      totalBytes: null,
    });
  } catch (e) {
    notify("Could not add download", String(e?.message || e));
  }
});

// ── Popup / Message Bridge ──────────────────────────────────────────────────

chrome.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  if (sender.id !== chrome.runtime.id) return false;
  if (sender.tab && msg?.type === "bypass_once" && /^https?:\/\//i.test(msg.url)) {
    remember(bypasses, msg.url, 8000);
    sendResponse({ ok: true });
    return false;
  }
  if (sender.url?.split(/[?#]/, 1)[0] !== chrome.runtime.getURL("popup.html")) return false;
  (async () => {
    await loadSettings();
    switch (msg?.type) {
      case "get_popup_state": {
        await syncState();
        let activeTabUrl = null;
        try {
          const [tab] = await (globalThis.browser || chrome).tabs.query({ active: true, currentWindow: true });
          activeTabUrl = !tab?.incognito && tab?.url && /^https?:/i.test(tab.url) ? tab.url : null;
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
          media: msg.media === true && /\.(m3u8|mpd)$/i.test(new URL(url).pathname),
          storeId: msg.storeId || undefined,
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
          const source = await sendNative("refresh_source", { id: d.id });
          const target = source?.url;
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
