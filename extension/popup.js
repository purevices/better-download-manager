// Better Download Manager — Popup UI Controller
// Pure ES module matching the monochrome design and controls of the desktop app.

const $ = (id) => document.getElementById(id);

let state = {
  tab: new URLSearchParams(location.search).get("tab") === "capture" ? "capture" : "downloads",
  appRunning: false,
  hostConnected: false,
  hostError: null,
  extensionId: "",
  activeTabUrl: null,
  downloads: [],
  globalDownBps: 0,
  settings: null,
  captureSettings: {
    autoCapture: true,
    forwardCookies: true,
    fallbackToBrowser: true,
    minSizeBytes: 0,
    excludedDomains: [],
  },
};

let pollTimer = null;
let toastTimer = null;

// ── Formatting ──────────────────────────────────────────────────────────────

function formatBytes(n) {
  if (n == null || Number.isNaN(n)) return "—";
  if (n < 1024) return `${Math.round(n)} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let v = n / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v >= 100 ? v.toFixed(0) : v >= 10 ? v.toFixed(1) : v.toFixed(2)} ${units[i]}`;
}

function formatEta(secs) {
  if (secs == null || !Number.isFinite(secs) || secs <= 0) return "";
  if (secs < 60) return `${Math.ceil(secs)}s`;
  const m = Math.floor(secs / 60);
  const s = Math.floor(secs % 60);
  if (m < 60) return `${m}m ${s}s`;
  const h = Math.floor(m / 60);
  return `${h}h ${m % 60}m`;
}

function hostOf(rawUrl) {
  try {
    return new URL(rawUrl).hostname.toLowerCase();
  } catch {
    return "";
  }
}

function glyph(id) {
  const template = $(id) || $("file-other");
  return template.content.firstElementChild.cloneNode(true);
}

function element(tag, className) {
  const node = document.createElement(tag);
  node.className = className;
  return node;
}

function showToast(msg) {
  const el = $("toast");
  el.textContent = msg;
  el.classList.remove("hidden");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.add("hidden"), 2200);
}

// ── Messaging ───────────────────────────────────────────────────────────────

function send(type, payload = {}) {
  return new Promise((resolve) => {
    if (!globalThis.chrome?.runtime?.sendMessage) {
      resolve({ ok: false, error: "Preview mode" });
      return;
    }
    chrome.runtime.sendMessage({ type, ...payload }, (res) => {
      if (chrome.runtime.lastError) {
        resolve({ ok: false, error: chrome.runtime.lastError.message });
      } else {
        resolve(res || { ok: false, error: "No response" });
      }
    });
  });
}

// ── Rendering ───────────────────────────────────────────────────────────────

function renderConnection() {
  const pill = $("conn-pill");
  const label = $("conn-label");
  const banner = $("offline-banner");
  const title = $("offline-title");
  const sub = $("offline-sub");
  const btn = $("btn-banner-action");

  pill.classList.remove("is-online", "is-offline");

  if (state.appRunning) {
    pill.classList.add("is-online");
    label.textContent = "Connected";
    banner.classList.add("hidden");
  } else if (state.hostConnected) {
    label.textContent = "App offline";
    banner.classList.remove("hidden");
    title.textContent = "Desktop app is closed";
    sub.textContent = "Open Better Download Manager, or start a download to launch it automatically.";
    btn.textContent = "Open app";
    btn.onclick = async () => {
      btn.disabled = true;
      await send("open_app");
      btn.disabled = false;
      await hydrate();
    };
  } else {
    pill.classList.add("is-offline");
    label.textContent = "Not set up";
    banner.classList.remove("hidden");
    title.textContent = "Finish setup in the app";
    sub.textContent = "Open Better Download Manager → Settings → Browser extension to connect.";
    btn.textContent = "Retry";
    btn.onclick = async () => {
      const res = await send("ping");
      if (res.ok && res.data?.appRunning) showToast("Connected to desktop app");
      else showToast(res.error || "Host not registered yet");
      await hydrate();
    };
  }
}

function renderTabs() {
  const isDl = state.tab === "downloads";
  $("tab-downloads").classList.toggle("is-active", isDl);
  $("tab-downloads").setAttribute("aria-selected", String(isDl));
  $("tab-capture").classList.toggle("is-active", !isDl);
  $("tab-capture").setAttribute("aria-selected", String(!isDl));
  $("tab-indicator").style.transform = isDl ? "translateX(0)" : "translateX(100%)";
  $("view-downloads").classList.toggle("hidden", !isDl);
  $("view-capture").classList.toggle("hidden", isDl);
}

function renderDownloads() {
  const listEl = $("download-list");
  const sorted = [...(state.downloads || [])].sort((a, b) => (b.addedAt || 0) - (a.addedAt || 0));
  const activeCount = sorted.filter(
    (d) => d.status === "downloading" || d.status === "queued" || d.status === "probing" || d.status === "verifying"
  ).length;

  const badge = $("active-badge");
  badge.textContent = String(activeCount);
  badge.classList.toggle("hidden", activeCount === 0);

  if (!sorted.length) {
    listEl.innerHTML = `
      <div class="empty">
        <div class="empty__mark">
          <svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="12" cy="12" r="9.25" stroke-opacity="0.22"/>
            <circle cx="12" cy="12" r="9.25" pathLength="100" stroke-dasharray="70 100" transform="rotate(-90 12 12)"/>
            <path d="M12 7.6V16M8.9 12.9L12 16L15.1 12.9"/>
          </svg>
        </div>
        <div class="empty__title">No downloads yet</div>
        <div class="empty__sub">Downloads you start in your browser will show up here automatically.</div>
      </div>`;
    return;
  }

  // Keep DOM compact (top 25 most recent).
  const shown = sorted.slice(0, 25);
  listEl.replaceChildren();

  for (const d of shown) {
    const item = document.createElement("div");
    const isErr = d.status === "error" || d.status === "needs_refresh" || d.checksumWarning;
    const isDone = d.status === "completed";
    const isPaused = d.status === "paused";
    const isActive = d.status === "downloading" || d.status === "probing" || d.status === "verifying";

    item.className = `dl-item${isErr ? " dl-item--err" : ""}`;
    item.setAttribute("role", "listitem");

    const pct =
      d.totalBytes && d.totalBytes > 0
        ? Math.min(100, Math.max(0, (d.downloadedBytes / d.totalBytes) * 100))
        : isDone
          ? 100
          : 0;

    const meta = element("span", isErr ? "dl-meta dl-meta--err" : "dl-meta num");
    const size = formatBytes(d.totalBytes);
    const amount = formatBytes(d.downloadedBytes) + " / " + size;
    const parts = [];
    if (d.checksumWarning) parts.push("Checksum mismatch");
    else if (d.status === "needs_refresh") parts.push("Link expired · click refresh");
    else if (d.status === "error") parts.push(d.error || "Failed");
    else if (isDone) parts.push(d.seeding ? "Seeding" : d.verified ? "Verified" : "Completed", formatBytes(d.totalBytes ?? d.downloadedBytes));
    else if (d.status === "verifying") parts.push("Verifying", amount);
    else if (isActive) parts.push(formatBytes(d.speedBps) + "/s", formatEta(d.etaSecs), amount);
    else if (isPaused) parts.push("Paused", amount);
    else parts.push("Queued", size);
    for (const text of parts.filter(Boolean)) {
      if (meta.childNodes.length) meta.append(element("span", "dot"));
      meta.append(document.createTextNode(text));
    }

    const showBar = !isDone;
    const barClass = isErr ? "bar__fill--err" : isPaused ? "bar__fill--paused" : !d.totalBytes && isActive ? "bar__fill--indeterminate" : "";

    const actions = document.createElement("div");
    actions.className = "dl-actions";

    if (d.status === "needs_refresh") {
      actions.appendChild(actionBtn("Refresh link in browser", "icon-retry", async () => {
        await send("start_refresh", { id: d.id });
        showToast("Re-download the file to refresh");
      }));
    } else if (isDone) {
      if (d.seeding) actions.appendChild(actionBtn("Stop sharing", "icon-pause", () => send("pause", { id: d.id })));
      if (!d.checksumWarning) actions.appendChild(actionBtn("Open file", "icon-open", () => send("open_file", { id: d.id })));
      actions.appendChild(actionBtn("Show in folder", "icon-folder", () => send("show_in_folder", { id: d.id })));
    } else if (isActive || d.status === "queued") {
      actions.appendChild(actionBtn("Pause", "icon-pause", async () => {
        await send("pause", { id: d.id });
        await poll();
      }));
    } else {
      actions.appendChild(actionBtn(isErr ? "Retry" : "Resume", isErr ? "icon-retry" : "icon-play", async () => {
        await send("resume", { id: d.id });
        await poll();
      }));
    }

    const top = document.createElement("div");
    top.className = "dl-top";
    const icon = element("div", "dl-glyph");
    icon.append(glyph("file-" + d.category));
    const info = element("div", "dl-info");
    const name = element("div", "dl-name");
    name.textContent = name.title = d.fileName;
    info.append(name, meta);
    top.append(icon, info, actions);
    item.appendChild(top);

    if (showBar) {
      const bar = document.createElement("div");
      bar.className = "bar";
      const fill = element("div", "bar__fill " + barClass);
      fill.style.width = pct.toFixed(1) + "%";
      bar.append(fill);
      item.appendChild(bar);
    }

    listEl.appendChild(item);
  }
}

function actionBtn(title, iconSvg, onClick) {
  const b = document.createElement("button");
  b.type = "button";
  b.className = "icon-btn icon-btn--xs";
  b.title = title;
  b.setAttribute("aria-label", title);
  b.append(glyph(iconSvg));
  b.addEventListener("click", (e) => {
    e.stopPropagation();
    onClick();
  });
  return b;
}

function renderCapture() {
  const cs = state.captureSettings;
  $("sw-viewable").setAttribute("aria-checked", String(cs.captureViewable !== false));
  $("sw-forms").setAttribute("aria-checked", String(cs.trackForms !== false));
  if (!$("rules-form").dataset.hydrated && cs.fileTypes) {
    $("file-types").value = cs.fileTypes.join(", ");
    $("skip-urls").value = (cs.excludedAddresses || []).join("\n");
    $("rules-form").dataset.hydrated = "true";
  }
  $("sw-auto").setAttribute("aria-checked", String(Boolean(cs.autoCapture)));
  $("sw-cookies").setAttribute("aria-checked", String(Boolean(cs.forwardCookies)));
  $("sw-fallback").setAttribute("aria-checked", String(Boolean(cs.fallbackToBrowser)));

  for (const btn of $("min-size-seg").querySelectorAll(".segmented__item")) {
    btn.classList.toggle("is-active", Number(btn.dataset.bytes) === Number(cs.minSizeBytes || 0));
  }

  const host = hostOf(state.activeTabUrl);
  const skipBtn = $("btn-skip-current");
  const excluded = cs.excludedDomains || [];
  if (host && !excluded.includes(host)) {
    skipBtn.textContent = `Skip ${host}`;
    skipBtn.classList.remove("hidden");
    skipBtn.onclick = () => updateCapture({ excludedDomains: [...excluded, host] });
  } else {
    skipBtn.classList.add("hidden");
  }

  const list = $("domain-list");
  list.replaceChildren();
  if (!excluded.length) {
    const empty = document.createElement("span");
    empty.style.cssText = "font-size:11px;color:var(--text-quaternary);";
    empty.textContent = "All HTTP/HTTPS sites are captured.";
    list.appendChild(empty);
  } else {
    for (const domain of excluded) {
      const chip = document.createElement("span");
      chip.className = "tag-chip";
      chip.textContent = domain;
      const x = document.createElement("button");
      x.type = "button";
      x.setAttribute("aria-label", `Remove ${domain}`);
      x.append(glyph("icon-x"));
      x.addEventListener("click", () =>
        updateCapture({ excludedDomains: excluded.filter((d) => d !== domain) })
      );
      chip.appendChild(x);
      list.appendChild(chip);
    }
  }

  $("ext-id").textContent = state.extensionId || globalThis.chrome?.runtime?.id || "—";
}

function renderFooter() {
  $("global-speed").textContent = `${formatBytes(state.globalDownBps || 0)}/s`;
  const mode = state.settings?.speedMode || "high";
  for (const btn of $("speed-mode-seg").querySelectorAll(".segmented__item")) {
    btn.classList.toggle("is-active", btn.dataset.mode === mode);
  }
}

function render() {
  renderConnection();
  renderTabs();
  renderDownloads();
  renderCapture();
  renderFooter();
}

// ── State Sync ──────────────────────────────────────────────────────────────

async function updateCapture(patch) {
  state.captureSettings = { ...state.captureSettings, ...patch };
  renderCapture();
  const res = await send("update_capture_settings", { patch });
  if (res.ok && res.captureSettings) {
    state.captureSettings = res.captureSettings;
    renderCapture();
  }
}

async function hydrate() {
  const res = await send("get_popup_state");
  if (res && res.ok) {
    state = {
      ...state,
      extensionId: res.extensionId || state.extensionId,
      hostConnected: Boolean(res.hostConnected),
      hostError: res.hostError || null,
      appRunning: Boolean(res.appRunning),
      downloads: Array.isArray(res.downloads) ? res.downloads : [],
      globalDownBps: Number(res.globalDownBps || 0),
      settings: res.settings || state.settings,
      captureSettings: res.captureSettings || state.captureSettings,
      activeTabUrl: res.activeTabUrl ?? state.activeTabUrl,
    };
  }
  render();
}

async function poll() {
  const res = await send("poll_state");
  if (res && res.ok) {
    state.hostConnected = Boolean(res.hostConnected);
    state.hostError = res.hostError || null;
    state.appRunning = Boolean(res.appRunning);
    state.downloads = Array.isArray(res.downloads) ? res.downloads : [];
    state.globalDownBps = Number(res.globalDownBps || 0);
    if (res.settings) state.settings = res.settings;
    renderConnection();
    renderDownloads();
    renderFooter();
  }
}

// ── Wire Events ─────────────────────────────────────────────────────────────

// Executed only by the popup's Find button. Results stay in this popup
// until the user selects individual links. Never inject player overlays.
function pageFiles(kind, width) {
  const links = new Set();
  const add = (url) => {
    if (links.size < 250 && /^https?:\/\//i.test(url)) {
      try {
        const parsed = new URL(url);
        if (!parsed.username && !parsed.password) links.add(parsed.href);
      } catch { /* malformed page resource */ }
    }
  };
  if (kind === "link") {
    for (const a of document.links) add(a.href);
  } else if (kind === "image") {
    for (const image of document.images) if (image.naturalWidth >= width) add(image.currentSrc || image.src);
  } else {
    for (const player of document.querySelectorAll("video, audio, source")) add(player.currentSrc || player.src);
    for (const entry of performance.getEntriesByType("resource")) {
      if (/\.(m3u8|mpd|mp4|webm|mp3|m4a)(?:\?|$)/i.test(entry.name)) add(entry.name);
    }
  }
  return [...links];
}

function wirePageFiles() {
  const list = $("page-list");
  const add = $("page-add");
  const kind = $("page-kind");
  const min = $("page-min");
  kind.onchange = () => {
    min.hidden = kind.value !== "image";
    list.replaceChildren();
    add.disabled = true;
  };
  $("page-scan").onclick = async () => {
    const api = globalThis.browser || chrome;
    try {
      const [tab] = await api.tabs.query({ active: true, currentWindow: true });
      if (!tab || tab.incognito || !/^https?:\/\//i.test(tab.url)) throw new Error("Restricted tab");
      const [{ result }] = await api.scripting.executeScript({
        target: { tabId: tab.id }, func: pageFiles, args: [kind.value, Math.max(0, Number(min.value) || 0)],
      });
      list.replaceChildren();
      add.disabled = true;
      if (!result.length) list.textContent = "No matching files found.";
      for (const link of result) {
        const url = new URL(link);
        const row = document.createElement("label");
        const choice = document.createElement("input");
        choice.type = "checkbox";
        choice.value = link;
        choice.dataset.referrer = tab.url;
        if (tab.cookieStoreId) choice.dataset.storeId = tab.cookieStoreId;
        if (kind.value === "media" && /\.(m3u8|mpd)$/i.test(url.pathname)) choice.dataset.media = "true";
        choice.onchange = () => { add.disabled = !list.querySelector(":checked"); };
        const name = document.createElement("span");
        name.textContent = url.hostname + " · " + (url.pathname.split("/").pop() || "/");
        if (choice.dataset.media) name.textContent += " → MKV";
        row.append(choice, name);
        list.append(row);
      }
    } catch {
      list.textContent = "Open an ordinary web page to find files.";
    }
  };
  add.onclick = async () => {
    add.disabled = true;
    let count = 0;
    for (const box of list.querySelectorAll(":checked")) {
      const result = await send("add_url", { url: box.value, referrer: box.dataset.referrer,
        storeId: box.dataset.storeId, media: box.dataset.media === "true" });
      if (result.ok) { box.checked = false; count++; }
    }
    add.disabled = !list.querySelector(":checked");
    showToast(count + " added" + (add.disabled ? "" : " · Some links failed"));
    await poll();
  };
}

function init() {
  wirePageFiles();
  // Tabs
  $("tab-downloads").addEventListener("click", () => {
    state.tab = "downloads";
    renderTabs();
  });
  $("tab-capture").addEventListener("click", () => {
    state.tab = "capture";
    renderTabs();
  });

  // Brand actions
  $("btn-open-app").addEventListener("click", async () => {
    const res = await send("open_app");
    if (!res.ok) showToast(res.error || "Could not open app");
    else await hydrate();
  });
  $("conn-pill").addEventListener("click", async () => {
    await send("ping");
    await hydrate();
    showToast(state.appRunning ? "Connected" : state.hostConnected ? "App offline" : "Native host not set up");
  });

  // Add URL
  $("add-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    const input = $("url-input");
    const url = input.value.trim();
    if (!/^https?:\/\//i.test(url)) {
      showToast("Paste a valid http:// or https:// URL");
      return;
    }
    const btn = $("btn-add");
    btn.disabled = true;
    const res = await send("add_url", { url, referrer: state.activeTabUrl || null });
    btn.disabled = false;
    if (res.ok) {
      input.value = "";
      showToast("Added to downloads");
      await poll();
    } else {
      showToast(res.error || "Failed to add download");
    }
  });

  // Capture toggles
  $("sw-viewable").addEventListener("click", () => updateCapture({ captureViewable: state.captureSettings.captureViewable === false }));
  $("sw-forms").addEventListener("click", () => updateCapture({ trackForms: state.captureSettings.trackForms === false }));
  $("rules-form").addEventListener("submit", async (event) => {
    event.preventDefault();
    const fileTypes = $("file-types").value.toLowerCase().split(/[,\s]+/).filter(Boolean);
    const excludedAddresses = $("skip-urls").value.split(/\n/).map((s) => s.trim()).filter(Boolean);
    await updateCapture({ fileTypes, excludedAddresses });
  });
  $("sw-auto").addEventListener("click", () => updateCapture({ autoCapture: !state.captureSettings.autoCapture }));
  $("sw-cookies").addEventListener("click", () => updateCapture({ forwardCookies: !state.captureSettings.forwardCookies }));
  $("sw-fallback").addEventListener("click", () => updateCapture({ fallbackToBrowser: !state.captureSettings.fallbackToBrowser }));

  for (const btn of $("min-size-seg").querySelectorAll(".segmented__item")) {
    btn.addEventListener("click", () => updateCapture({ minSizeBytes: Number(btn.dataset.bytes) }));
  }

  $("domain-form").addEventListener("submit", (e) => {
    e.preventDefault();
    const input = $("domain-input");
    const clean = input.value.trim().toLowerCase().replace(/^https?:\/\//, "").split("/")[0].replace(/^\.+/, "");
    if (!clean) return;
    const list = state.captureSettings.excludedDomains || [];
    if (!list.includes(clean)) {
      updateCapture({ excludedDomains: [...list, clean] });
    }
    input.value = "";
  });

  $("btn-copy-id").addEventListener("click", async () => {
    const id = $("ext-id").textContent;
    if (!id || id === "—") return;
    try {
      await navigator.clipboard.writeText(id);
      showToast("Extension ID copied");
    } catch {
      showToast("Could not copy");
    }
  });

  // Footer
  for (const btn of $("speed-mode-seg").querySelectorAll(".segmented__item")) {
    btn.addEventListener("click", async () => {
      const mode = btn.dataset.mode;
      const res = await send("set_speed_mode", { mode });
      if (res.ok) {
        if (state.settings) state.settings.speedMode = mode;
        renderFooter();
      } else {
        showToast(res.error || "App is offline");
      }
    });
  }

  $("btn-pause-all").addEventListener("click", async () => {
    await send("pause_all");
    await poll();
  });
  $("btn-resume-all").addEventListener("click", async () => {
    await send("resume_all");
    await poll();
  });

  // Allow demo mode when previewing popup.html in a plain browser tab.
  if (!globalThis.chrome?.runtime?.sendMessage) {
    state = {
      ...state,
      appRunning: true,
      hostConnected: true,
      extensionId: "obiabnhgpjjgdpiihpedpiedoockglmi",
      activeTabUrl: "https://ubuntu.com/download/desktop",
      globalDownBps: 31.4 * 1024 * 1024,
      settings: { speedMode: "high" },
      captureSettings: {
        autoCapture: true,
        forwardCookies: true,
        fallbackToBrowser: true,
        minSizeBytes: 0,
        excludedDomains: ["localhost"],
      },
      downloads: [
        {
          id: "1",
          fileName: "ubuntu-26.04-desktop-amd64.iso",
          url: "https://releases.ubuntu.com/ubuntu-26.04-desktop-amd64.iso",
          totalBytes: 6.2 * 1024 * 1024 * 1024,
          downloadedBytes: 2.84 * 1024 * 1024 * 1024,
          speedBps: 24.8 * 1024 * 1024,
          etaSecs: 142,
          status: "downloading",
          category: "archive",
          addedAt: Date.now() - 10_000,
        },
        {
          id: "2",
          fileName: "Blender-5.1-windows-x64.msi",
          url: "https://download.blender.org/Blender-5.1-windows-x64.msi",
          totalBytes: 412 * 1024 * 1024,
          downloadedBytes: 288 * 1024 * 1024,
          speedBps: 6.6 * 1024 * 1024,
          etaSecs: 19,
          status: "downloading",
          category: "program",
          addedAt: Date.now() - 40_000,
        },
        {
          id: "3",
          fileName: "Melty-Setup-1.0.182.exe",
          url: "https://cdn.example.net/Melty-Setup-1.0.182.exe",
          totalBytes: 99.7 * 1024 * 1024,
          downloadedBytes: 31.4 * 1024 * 1024,
          speedBps: 0,
          etaSecs: null,
          status: "needs_refresh",
          category: "program",
          addedAt: Date.now() - 90_000,
        },
        {
          id: "4",
          fileName: "ChessHv3-main.zip",
          url: "https://github.com/example/ChessHv3-main.zip",
          totalBytes: 87.1 * 1024 * 1024,
          downloadedBytes: 87.1 * 1024 * 1024,
          speedBps: 0,
          etaSecs: null,
          status: "completed",
          category: "archive",
          addedAt: Date.now() - 300_000,
        },
      ],
    };
    render();
    return;
  }

  hydrate();
  pollTimer = setInterval(poll, 800);
  window.addEventListener("unload", () => clearInterval(pollTimer));
}

init();
