// Better Download Manager — Popup UI Controller
// Pure ES module matching the monochrome design and controls of the desktop app.

const $ = (id) => document.getElementById(id);

let state = {
  tab: "downloads",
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

function categoryIcon(category) {
  const inner = {
    video: `<path d="m10 9.5 4.5 2.5-4.5 2.5Z" fill="currentColor" stroke="none"/>`,
    audio: `<path d="M10.5 15.5V9.2l4.5-1v6"/><circle cx="9.5" cy="15.5" r="1.2" fill="currentColor"/><circle cx="14" cy="14.2" r="1.2" fill="currentColor"/>`,
    archive: `<path d="M12 7.5v1.5M12 10.5v1.5M12 13.5v1.5M11 16.5h2v1.5h-2z"/>`,
    program: `<rect x="8" y="9" width="8" height="7" rx="1.2"/><path d="M8 11.3h8"/>`,
    document: `<path d="M8.5 11h7M8.5 13.7h7M8.5 16.4h4.5"/>`,
    image: `<circle cx="10" cy="10.5" r="1.2"/><path d="m7.5 17 3.4-3.4 2.1 2.1 1.5-1.5 2 2.8"/>`,
    other: `<path d="M9 12.5h6M9 15.5h4"/>`,
  }[category || "other"];

  return `<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="M6 3.5h8l4.5 4.5v11.5a1.5 1.5 0 0 1-1.5 1.5H6a1.5 1.5 0 0 1-1.5-1.5V5A1.5 1.5 0 0 1 6 3.5Z" opacity="0.9"/><path d="M14 3.5V8h4.5" opacity="0.55"/>${inner}</svg>`;
}

const ICONS = {
  play: `<svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor"><path d="M8 5.6v12.8a1 1 0 0 0 1.5.86l10.2-6.4a1 1 0 0 0 0-1.72L9.5 4.74A1 1 0 0 0 8 5.6Z"/></svg>`,
  pause: `<svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor"><rect x="6.5" y="5" width="4" height="14" rx="1.2"/><rect x="13.5" y="5" width="4" height="14" rx="1.2"/></svg>`,
  folder: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 7.5a2 2 0 0 1 2-2h3.6l2 2.2h7.4a2 2 0 0 1 2 2v7.8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2Z"/></svg>`,
  open: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M14 4h6v6"/><path d="M20 4 11 13"/><path d="M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4"/></svg>`,
  retry: `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 12a8 8 0 0 1 13.7-5.6L20 8.5"/><path d="M20 4v4.5h-4.5"/><path d="M20 12a8 8 0 0 1-13.7 5.6L4 15.5"/><path d="M4 20v-4.5h4.5"/></svg>`,
  x: `<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M6 6l12 12M18 6 6 18"/></svg>`,
};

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
    (d) => d.status === "downloading" || d.status === "queued" || d.status === "probing"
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
  listEl.innerHTML = "";

  for (const d of shown) {
    const item = document.createElement("div");
    const isErr = d.status === "error" || d.status === "needs_refresh";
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

    let metaHtml = "";
    if (d.status === "needs_refresh") {
      metaHtml = `<span class="dl-meta dl-meta--err">Link expired · click refresh</span>`;
    } else if (d.status === "error") {
      metaHtml = `<span class="dl-meta dl-meta--err">${escapeHtml(d.error || "Failed")}</span>`;
    } else if (isDone) {
      metaHtml = `<span class="dl-meta num">Completed<span class="dot"></span>${formatBytes(d.totalBytes ?? d.downloadedBytes)}</span>`;
    } else if (isActive) {
      const eta = formatEta(d.etaSecs);
      metaHtml = `<span class="dl-meta num">${formatBytes(d.speedBps)}/s${eta ? `<span class="dot"></span>${eta}` : ""}<span class="dot"></span>${formatBytes(d.downloadedBytes)} / ${formatBytes(d.totalBytes)}</span>`;
    } else if (isPaused) {
      metaHtml = `<span class="dl-meta num">Paused<span class="dot"></span>${formatBytes(d.downloadedBytes)} / ${formatBytes(d.totalBytes)}</span>`;
    } else {
      metaHtml = `<span class="dl-meta num">Queued<span class="dot"></span>${formatBytes(d.totalBytes)}</span>`;
    }

    const showBar = !isDone;
    const barClass = isErr ? "bar__fill--err" : isPaused ? "bar__fill--paused" : !d.totalBytes && isActive ? "bar__fill--indeterminate" : "";

    const actions = document.createElement("div");
    actions.className = "dl-actions";

    if (d.status === "needs_refresh") {
      actions.appendChild(actionBtn("Refresh link in browser", ICONS.retry, async () => {
        await send("start_refresh", { id: d.id });
        showToast("Re-download the file to refresh");
      }));
    } else if (isDone) {
      actions.appendChild(actionBtn("Open file", ICONS.open, () => send("open_file", { id: d.id })));
      actions.appendChild(actionBtn("Show in folder", ICONS.folder, () => send("show_in_folder", { id: d.id })));
    } else if (isActive || d.status === "queued") {
      actions.appendChild(actionBtn("Pause", ICONS.pause, async () => {
        await send("pause", { id: d.id });
        await poll();
      }));
    } else {
      actions.appendChild(actionBtn(isErr ? "Retry" : "Resume", isErr ? ICONS.retry : ICONS.play, async () => {
        await send("resume", { id: d.id });
        await poll();
      }));
    }

    const top = document.createElement("div");
    top.className = "dl-top";
    top.innerHTML = `
      <div class="dl-glyph">${categoryIcon(d.category)}</div>
      <div class="dl-info">
        <div class="dl-name" title="${escapeAttr(d.fileName)}">${escapeHtml(d.fileName)}</div>
        ${metaHtml}
      </div>`;
    top.appendChild(actions);
    item.appendChild(top);

    if (showBar) {
      const bar = document.createElement("div");
      bar.className = "bar";
      bar.innerHTML = `<div class="bar__fill ${barClass}" style="width:${pct.toFixed(1)}%"></div>`;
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
  b.innerHTML = iconSvg;
  b.addEventListener("click", (e) => {
    e.stopPropagation();
    onClick();
  });
  return b;
}

function renderCapture() {
  const cs = state.captureSettings;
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
  list.innerHTML = "";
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
      x.innerHTML = ICONS.x;
      x.addEventListener("click", () =>
        updateCapture({ excludedDomains: excluded.filter((d) => d !== domain) })
      );
      chip.appendChild(x);
      list.appendChild(chip);
    }
  }

  $("ext-id").textContent = state.extensionId || chrome?.runtime?.id || "—";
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

function escapeHtml(s) {
  return String(s ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function escapeAttr(s) {
  return escapeHtml(s).replace(/'/g, "&#39;");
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

function init() {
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
    if (new URLSearchParams(location.search).get("tab") === "capture") {
      state.tab = "capture";
      renderTabs();
    }
    return;
  }

  hydrate();
  pollTimer = setInterval(poll, 800);
  window.addEventListener("unload", () => clearInterval(pollTimer));
}

init();
