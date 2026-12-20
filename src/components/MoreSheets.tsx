import { useEffect, useRef, useState } from "react";
import { Sheet } from "./Sheet";
import { Pressable, Segmented, Switch } from "./Controls";
import { FileGlyph, Icon } from "./Icons";
import { setState, useStore } from "../lib/store";
import { actions, looksLikeUrl, toast } from "../lib/actions";
import { tr, useLanguage, useTheme, setLanguage, setTheme, type Language, type Theme } from "../lib/appearance";
import { useTools } from "../lib/tools";
import { getApi, isTauri } from "../lib/api";
import { formatBytes, hostOf, percent } from "../lib/format";
import { refreshExtensionStatus } from "./ExtensionSheet";

/** A download whose signed link expired (403/410): paste a fresh link, keep the progress. */
export function RefreshSheet() {
  const id = useStore((s) => s.refreshId);
  const d = useStore((s) => (s.refreshId ? s.downloads[s.refreshId] : undefined));
  const [url, setUrl] = useState("");
  const [busy, setBusy] = useState(false);
  const ref = useRef<HTMLInputElement>(null);
  const close = () => setState({ refreshId: null });

  useEffect(() => {
    if (id) {
      setUrl("");
      setTimeout(() => ref.current?.focus(), 60);
    }
  }, [id]);

  const submit = async () => {
    if (!id || !looksLikeUrl(url.trim())) return;
    setBusy(true);
    const ok = await actions.refreshUrl(id, url.trim());
    setBusy(false);
    if (ok) close();
  };
  const pct = d ? percent(d.downloadedBytes, d.totalBytes) : null;

  return (
    <Sheet open={!!id && !!d} onClose={close} width={480} label={tr("Refresh link")}>
      {d && (
        <form
          className="add"
          onSubmit={(e) => {
            e.preventDefault();
            submit();
          }}
        >
          <div className="sheet__header">
            <div className="sheet__title">{tr("Refresh link")}</div>
            <button type="button" className="icon-btn" onClick={close} aria-label={tr("Close")}>
              <Icon.X size={15} />
            </button>
          </div>
          <div className="probe-card">
            <div className="probe-card__glyph">
              <FileGlyph category={d.category} size={22} />
            </div>
            <div className="probe-card__main">
              <div className="truncate strong">{d.fileName}</div>
              <div className="probe-card__meta">
                <span className="num">
                  {formatBytes(d.downloadedBytes)} {tr("of")} {formatBytes(d.totalBytes)}
                </span>
                {pct != null && <span className="tag">{Math.floor(pct)}{tr("% kept")}</span>}
              </div>
            </div>
          </div>
          <p className="hint">
            {tr("The server at")} <strong>{hostOf(d.url) || tr("this site")}</strong> {tr("rejected the old link")}
            {d.httpStatus ? ` (HTTP ${d.httpStatus})` : ""}{tr(". Signed links often expire. Start the download again in your browser, copy the new link, and paste it here. Your progress is kept if the file is unchanged.")}
          </p>
          <label className="field">
            <span className="field__label">{tr("New link")}</span>
            <input ref={ref} dir="ltr" className="input" value={url} placeholder="https://…" spellCheck={false} onChange={(e) => setUrl(e.target.value)} />
          </label>
          <div className="sheet__footer sheet__footer--end">
            <div className="sheet__actions">
              <Pressable className="btn btn--ghost" onClick={close}>
                {tr("Cancel")}
              </Pressable>
              <Pressable className="btn btn--primary" type="submit" disabled={busy || !looksLikeUrl(url.trim())}>
                <Icon.Retry size={15} /> {tr("Continue download")}
              </Pressable>
            </div>
          </div>
        </form>
      )}
    </Sheet>
  );
}

const MB = 1024 * 1024;

export function SettingsSheet() {
  const open = useStore((s) => s.settingsOpen);
  const st = useStore((s) => s.settings);
  const ext = useStore((s) => s.extensionStatus);
  const [tab, setTab] = useState("general");
  const tools = useTools(open);
  const theme = useTheme();
  const language = useLanguage();
  const close = () => setState({ settingsOpen: false });

  useEffect(() => {
    if (open) refreshExtensionStatus();
  }, [open]);

  return (
    <Sheet open={open} onClose={close} width={570} label={tr("Settings")}>
      {st && (
        <div className="add settings">
          <div className="sheet__header">
            <div className="sheet__title">{tr("Settings")}</div>
            <button type="button" className="icon-btn" onClick={close} aria-label={tr("Close")}>
              <Icon.X size={15} />
            </button>
          </div>

          <Segmented label={tr("Settings sections")} value={tab} onChange={setTab} options={[
            { value: "general", label: tr("General") }, { value: "network", label: tr("Transfers") },
            { value: "folders", label: tr("Folders") }, { value: "schedule", label: tr("Schedule") },
            { value: "tools", label: tr("Tools") },
          ]} />
          <div className="settings__body" key={tab}>
          {tab === "general" && <div className="settings__list">
            <SettingRow title={tr("Appearance")} sub={tr("Follow Windows or choose a theme.")}>
              <Segmented<Theme> label={tr("Appearance")} size="sm" value={theme} onChange={setTheme} options={[
                { value: "system", label: tr("System") }, { value: "light", label: tr("Light") },
                { value: "dark", label: tr("Dark") }, { value: "black", label: "OLED", title: tr("True black") },
              ]} />
            </SettingRow>
            <SettingRow title={tr("Language")} sub={tr("Change the desktop interface.")}>
              <select className="input tool-select" value={language} aria-label={tr("Language")} onChange={(e) => setLanguage(e.target.value as Language)}>
                <option value="en" lang="en">English</option>
                <option value="es" lang="es">Español</option>
                <option value="ar" lang="ar">العربية</option>
              </select>
            </SettingRow>
            <SettingRow
              title={tr("Browser extension")}
              sub={
                ext?.connected
                  ? tr("Connected. Browser downloads open here.")
                  : ext?.installed
                    ? tr("Connector installed, waiting for the extension.")
                    : tr("Catch downloads from Chrome, Edge, Firefox, Brave, Vivaldi and Opera.")
              }
            >
              <Pressable
                className={ext?.connected ? "btn btn--ghost btn--sm" : "btn btn--primary btn--sm"}
                onClick={() => setState({ settingsOpen: false, extensionOpen: true })}
              >
                {ext?.connected ? (
                  <>
                    <span className="live-dot" aria-hidden="true" /> {tr("Manage")}
                  </>
                ) : (
                  tr("Set up")
                )}
              </Pressable>
            </SettingRow>
            <SettingRow title={tr("Close to tray")} sub={tr("Keep downloads running when you close the window. Use Quit to exit.")}>
              <Switch on={st.closeToTray} onChange={(v) => actions.updateSettings({ closeToTray: v })} label={tr("Close to tray")} />
            </SettingRow>
            <SettingRow title={tr("Windows notifications")} sub={tr("When the app is in the background, report completed downloads, failures and expired links.")}>
              <Switch on={st.notifications} onChange={(v) => actions.updateSettings({ notifications: v })} label={tr("Windows notifications")} />
            </SettingRow>
            <SettingRow title={tr("Watch clipboard")} sub={tr("Offer copied file links for review. No network request until you review a link.")}>
              <Switch on={st.monitorClipboard} onChange={(v) => actions.updateSettings({ monitorClipboard: v })} label={tr("Watch clipboard")} />
            </SettingRow>
            <SettingRow title={tr("Start with Windows")} sub={tr("Launch minimized to the tray.")}>
              <Switch on={st.startWithWindows} onChange={(v) => actions.updateSettings({ startWithWindows: v })} label={tr("Start with Windows")} />
            </SettingRow>
            {isTauri && <Updates enabled={st.checkUpdates} />}
          </div>}
          {tab === "network" && <div className="settings__list">
            <SettingRow title={tr("Downloads at once")} sub={tr("Choose how many files to download in parallel. The rest stay queued.")}>
              <Segmented
                label={tr("Downloads at once")}
                size="sm"
                value={String(st.maxConcurrent) as "1" | "2" | "3" | "5" | "8"}
                onChange={(v) => actions.updateSettings({ maxConcurrent: Number(v) })}
                options={["1", "2", "3", "5", "8"].map((v) => ({ value: v as "1", label: v }))}
              />
            </SettingRow>
            <SettingRow title={tr("Max connections per file")} sub={tr("The engine ramps up only while extra connections still add speed.")}>
              <Segmented
                label={tr("Max connections")}
                size="sm"
                value={String(st.maxConnectionsPerDownload) as "4" | "8" | "16"}
                onChange={(v) => actions.updateSettings({ maxConnectionsPerDownload: Number(v) })}
                options={["4", "8", "16"].map((v) => ({ value: v as "4", label: v }))}
              />
            </SettingRow>
            <SettingRow title={tr("Speed limit")} sub={tr("Applied when the limiter in the status bar is on.")}>
              <Segmented
                label={tr("Speed limit")}
                size="sm"
                value={String(Math.round((st.speedLimitBps ?? 20 * MB) / MB)) as "1"}
                onChange={(v) => actions.updateSettings({ speedLimitBps: Number(v) * MB })}
                options={["1", "5", "10", "20", "50"].map((v) => ({ value: v as "1", label: `${v} MB/s` }))}
              />
            </SettingRow>
            <SettingRow title={tr("Keep PC awake while downloading")} sub={tr("Windows can sleep again when all transfers stop.")}>
              <Switch on={st.preventSleep} onChange={(v) => actions.updateSettings({ preventSleep: v })} label={tr("Keep PC awake")} />
            </SettingRow>
            <SettingRow title={tr("Automatic retries")} sub={tr("After short retries, wait and try again on temporary server or network errors.")}>
              <Segmented label={tr("Automatic retries")} size="sm" value={String(st.maxRetries)} onChange={(v) => actions.updateSettings({ maxRetries: Number(v) })} options={["0", "1", "3", "6"].map((v) => ({ value: v, label: v === "0" ? tr("Off") : v }))} />
            </SettingRow>
          </div>}
          {tab === "tools" && <div className="settings__list">
            <SettingRow title={tr("Video downloads")} sub={tr("Uses yt-dlp to find streams and FFmpeg 7 or newer to combine the tracks. Install both in PATH or the tools folder beside the app.")}>
              <div className="tool-list">
                <span>yt-dlp · {tools ? tools.ytDlp ? tr("Found") : tr("Missing") : "…"}</span>
                <span>FFmpeg · {tools ? tools.ffmpeg ? tr("Found") : tr("Missing") : "…"}</span>
              </div>
            </SettingRow>
            <SettingRow title={tr("Video quality")} sub={tr("Highest resolution to request when adding a video.")}>
              <select className="input tool-select" aria-label={tr("Video quality")} value={st.mediaHeight || 0} onChange={(e) => actions.updateSettings({ mediaHeight: Number(e.target.value) || null })}>
                <option value="0">{tr("Best available")}</option>
                {[480, 720, 1080, 1440, 2160].map((h) => <option key={h} value={h}>{h}p</option>)}
              </select>
            </SettingRow>
            <SettingRow title="BitTorrent" sub={tools?.torrents === false ? tr("BitTorrent is unavailable in this build.") : tr("Add magnets and .torrent files. Peers and trackers can see your IP address. Turning this off pauses peer transfers.")}>
              {tools?.torrents && <Switch on={st.allowTorrents} onChange={(v) => actions.updateSettings({ allowTorrents: v, torrentUploadBps: null, seedTorrents: false })} label={tr("Enable BitTorrent")} />}
            </SettingRow>
            {tools?.torrents && st.allowTorrents && <SettingRow title={tr("Share with peers")} sub={tr("Limit uploads per torrent. Sharing is blocked on metered or unknown networks.")}>
              <select className="input tool-select" aria-label={tr("Share with peers")} value={st.torrentUploadBps || 0} onChange={(e) => actions.updateSettings({ torrentUploadBps: Number(e.target.value) || null, seedTorrents: !!Number(e.target.value) && st.seedTorrents })}>
                <option value="0">{tr("Off")}</option>
                {[32, 64, 128, 256, 512, 1024].map((n) => <option key={n} value={n * 1024}>{n} KB/s</option>)}
              </select>
            </SettingRow>}
            {tools?.torrents && st.allowTorrents && !!st.torrentUploadBps && <SettingRow title={tr("Seed completed torrents")} sub={tr("Stop at a 1:1 share ratio or after 30 minutes. You can stop sharing earlier in File.")}>
              <Switch on={st.seedTorrents} onChange={(seedTorrents) => actions.updateSettings({ seedTorrents })} label={tr("Seed completed torrents")} />
            </SettingRow>}
          </div>}
          {tab === "folders" && <>
          <div className="field">
            <span className="field__label">{tr("Download folder")}</span>
            <div className="path-row">
              <div className="input input--path" title={st.downloadDir}>
                <Icon.Folder size={14} />
                <span className="truncate">{st.downloadDir}</span>
              </div>
              <Pressable
                className="btn btn--ghost"
                onClick={async () => {
                  const p = await (await getApi()).pickFolder(st.downloadDir);
                  if (p) actions.updateSettings({ downloadDir: p });
                }}
              >
                {tr("Browse")}
              </Pressable>
            </div>
          </div>

            <div className="settings__list">
              {categories.map(([key, label]) => {
                const current = st.categoryDirs[key];
                const save = (path?: string) => {
                  const dirs = { ...st.categoryDirs };
                  if (path) dirs[key] = path;
                  else delete dirs[key];
                  actions.updateSettings({ categoryDirs: dirs });
                };
                return <SettingRow key={key} title={tr(label)} sub={current || tr("Default folder")}>
                  {current && <Pressable className="btn btn--ghost btn--sm" onClick={() => save()}>{tr("Reset")}</Pressable>}
                  <Pressable className="btn btn--ghost btn--sm" onClick={async () => {
                    const path = await (await getApi()).pickFolder(current || st.downloadDir);
                    if (path) save(path);
                  }}>{tr("Browse")}</Pressable>
                </SettingRow>;
              })}
            </div>
          </>}
          {tab === "schedule" && <ScheduleSettings schedule={st.schedule} />}
          </div>
        </div>
      )}
    </Sheet>
  );
}

function SettingRow({ title, sub, children }: { title: string; sub: string; children: React.ReactNode }) {
  return (
    <div className="setting-row">
      <div className="setting-row__text">
        <div className="setting-row__title">{title}</div>
        <div className="setting-row__sub">{sub}</div>
      </div>
      <div className="setting-row__control">{children}</div>
    </div>
  );
}

const categories = [
  ["video", "Videos"], ["audio", "Audio"], ["archive", "Archives"], ["program", "Programs"],
  ["document", "Documents"], ["image", "Images"], ["other", "Other files"],
] as const;

type PowerAction = "sleep" | "shutdown" | null;
type PowerStatus = { action: PowerAction; seconds: number | null };

async function setPower(action: PowerAction) {
  try {
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("arm_power", { action });
    window.dispatchEvent(new Event("power-change"));
  } catch (e) {
    toast({ kind: "error", title: tr("After downloads"), body: String(e) });
  }
}

export function PowerBanner() {
  const [status, setStatus] = useState<PowerStatus>({ action: null, seconds: null });
  useEffect(() => {
    if (!isTauri) return;
    let cancelled = false;
    let timer: number | undefined;
    const refresh = async () => {
      clearTimeout(timer);
      const { invoke } = await import("@tauri-apps/api/core");
      const next = await invoke<PowerStatus>("power_status");
      if (cancelled) return;
      setStatus(next);
      if (next.action) timer = window.setTimeout(refresh, 1000);
    };
    const sub = import("@tauri-apps/api/event").then(({ listen }) => listen<string>("power-error", ({ payload }) => {
      toast({ kind: "error", title: tr("After downloads"), body: payload });
      void refresh();
    }));
    void refresh();
    window.addEventListener("power-change", refresh);
    return () => {
      cancelled = true;
      clearTimeout(timer);
      window.removeEventListener("power-change", refresh);
      void sub.then((unsubscribe) => unsubscribe());
    };
  }, []);
  if (!status.action) return null;
  return <div className="clipboard-offer power-banner" role="alert">
    <span>{status.action === "sleep" ? tr("Sleep") : tr("Shut down")} {status.seconds == null ? tr("when downloads finish") : 'in ' + status.seconds + ' seconds'}</span>
    <Pressable className="btn btn--primary btn--sm" onClick={() => setPower(null)}>{tr("Cancel")}</Pressable>
  </div>;
}

function ScheduleSettings({ schedule }: { schedule: import("../lib/types").Schedule | null }) {
  const time = (n: number) => [Math.floor(n / 60), n % 60].map((v) => String(v).padStart(2, "0")).join(":");
  const minutes = (s: string) => Number(s.slice(0, 2)) * 60 + Number(s.slice(3));
  const [start, setStart] = useState(time(schedule?.start ?? 60));
  const [end, setEnd] = useState(time(schedule?.stop ?? 420));
  const [wake, setWake] = useState(schedule?.wake ?? false);
  const dirty = !schedule || schedule.start !== minutes(start) || schedule.stop !== minutes(end) || schedule.wake !== wake;
  const valid = start && end && start !== end;
  return <>
    <div className="settings__list">
      <SettingRow title={tr("Daily download window")} sub={schedule ? tr("Enabled ·") + " " + time(schedule.start) + ' – ' + time(schedule.stop) : tr("Off · Queued files start immediately.")}>
        {schedule && <Pressable className="btn btn--ghost btn--sm" onClick={() => actions.updateSettings({ schedule: null })}>{tr("Turn off")}</Pressable>}
      </SettingRow>
      <div className="setting-row schedule-times">
        <label className="field">{tr("Start")}<input className="input" type="time" required value={start} onChange={(e) => setStart(e.target.value)} /></label>
        <label className="field">{tr("Stop")}<input className="input" type="time" required value={end} onChange={(e) => setEnd(e.target.value)} /></label>
        <Pressable className="btn btn--primary" disabled={!valid || !dirty} onClick={() => actions.updateSettings({ schedule: { start: minutes(start), stop: minutes(end), wake } })}>
          {schedule ? tr("Save window") : tr("Enable")}
        </Pressable>
      </div>
      <SettingRow title={tr("Wake PC at start")} sub={tr("Requires Windows wake timers and the app running in the tray.")}>
        <Switch on={wake} onChange={setWake} label={tr("Wake PC at start")} />
      </SettingRow>
    </div>
    <p className="hint">{tr("Times use the PC clock. At the stop time, active downloads return to the queue. Files you paused stay paused. Non-resumable files restart from the beginning.")}</p>
    {isTauri && <div className="settings__list">
      <SettingRow title={tr("After downloads finish")} sub={tr("One time only. Includes a 60-second countdown and a Cancel button.")}>
        <Pressable className="btn btn--ghost btn--sm" onClick={() => setPower("sleep")}>{tr("Sleep")}</Pressable>
        <Pressable className="btn btn--ghost btn--sm" onClick={() => setPower("shutdown")}>{tr("Shut down")}</Pressable>
      </SettingRow>
    </div>}
  </>;
}

export async function checkUpdates(manual = false) {
  const { invoke } = await import("@tauri-apps/api/core");
  try {
    if (!await invoke<boolean>("update_support")) return;
    const version = await invoke<string | null>("check_update");
    if (version) {
      toast({ kind: "info", title: tr("Update available"), body: "Better Download Manager " + version, action: {
        label: tr("Install"), run: async () => {
          try { await invoke("install_update", { version }); }
          catch (e) { toast({ kind: "error", title: tr("Update failed"), body: String(e) }); }
        },
      } }, 20000);
    } else if (manual) toast({ kind: "info", title: tr("You’re up to date") });
  } catch (e) {
    if (manual) toast({ kind: "error", title: tr("Update check failed"), body: String(e) });
  }
}

function Updates({ enabled }: { enabled: boolean }) {
  const [supported, setSupported] = useState(false);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    void import("@tauri-apps/api/core").then(({ invoke }) => invoke<boolean>("update_support")).then(setSupported);
  }, []);
  return <SettingRow title={tr("App updates")} sub={supported ? tr("Check on startup. Ask before installing a signed release.") : tr("This build uses manual updates from GitHub.")}>
    <Pressable className="btn btn--ghost btn--sm" disabled={busy} onClick={async () => {
      setBusy(true);
      try {
        if (supported) await checkUpdates(true);
        else await (await import("@tauri-apps/api/core")).invoke("open_releases");
      } catch (e) {
        toast({ kind: "error", title: tr("Could not open releases"), body: String(e) });
      } finally { setBusy(false); }
    }}>{supported ? tr("Check now") : tr("Releases")}</Pressable>
    {supported && <Switch on={enabled} onChange={(v) => actions.updateSettings({ checkUpdates: v })} label={tr("Check on startup")} />}
  </SettingRow>;
}
