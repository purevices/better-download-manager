import { useEffect, useRef, useState } from "react";
import { Sheet } from "./Sheet";
import { Pressable, Segmented, Switch } from "./Controls";
import { FileGlyph, Icon } from "./Icons";
import { setState, useStore } from "../lib/store";
import { actions } from "../lib/actions";
import { getApi } from "../lib/api";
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
    if (!id || !/^https?:\/\//i.test(url.trim())) return;
    setBusy(true);
    const ok = await actions.refreshUrl(id, url.trim());
    setBusy(false);
    if (ok) close();
  };
  const pct = d ? percent(d.downloadedBytes, d.totalBytes) : null;

  return (
    <Sheet open={!!id && !!d} onClose={close} width={480} label="Refresh link">
      {d && (
        <form
          className="add"
          onSubmit={(e) => {
            e.preventDefault();
            submit();
          }}
        >
          <div className="sheet__header">
            <div className="sheet__title">Refresh link</div>
            <button type="button" className="icon-btn" onClick={close} aria-label="Close">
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
                  {formatBytes(d.downloadedBytes)} of {formatBytes(d.totalBytes)}
                </span>
                {pct != null && <span className="tag">{Math.floor(pct)}% kept</span>}
              </div>
            </div>
          </div>
          <p className="hint">
            The server at <strong>{hostOf(d.url) || "this site"}</strong> rejected the old link
            {d.httpStatus ? ` (HTTP ${d.httpStatus})` : ""}. Signed links often expire. Start the download again in your browser, copy
            the new link, and paste it here. Your progress is kept if the file is unchanged.
          </p>
          <label className="field">
            <span className="field__label">New link</span>
            <input ref={ref} className="input" value={url} placeholder="https://…" spellCheck={false} onChange={(e) => setUrl(e.target.value)} />
          </label>
          <div className="sheet__footer sheet__footer--end">
            <div className="sheet__actions">
              <Pressable className="btn btn--ghost" onClick={close}>
                Cancel
              </Pressable>
              <Pressable className="btn btn--primary" type="submit" disabled={busy || !/^https?:\/\//i.test(url.trim())}>
                <Icon.Retry size={15} /> Continue download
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
  const [black, setBlack] = useState(() => readBlack());
  const close = () => setState({ settingsOpen: false });

  useEffect(() => {
    if (open) refreshExtensionStatus();
  }, [open]);

  useEffect(() => {
    document.documentElement.dataset.black = String(black);
    try {
      localStorage.setItem("bdm.trueBlack", String(black));
    } catch {
      /* ignore */
    }
  }, [black]);

  return (
    <Sheet open={open} onClose={close} width={520} label="Settings">
      {st && (
        <div className="add settings">
          <div className="sheet__header">
            <div className="sheet__title">Settings</div>
            <button type="button" className="icon-btn" onClick={close} aria-label="Close">
              <Icon.X size={15} />
            </button>
          </div>

          <div className="field">
            <span className="field__label">Download folder</span>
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
                Browse
              </Pressable>
            </div>
          </div>

          <div className="settings__list">
            <SettingRow
              title="Browser extension"
              sub={
                ext?.connected
                  ? "Connected. Browser downloads open here."
                  : ext?.installed
                    ? "Connector installed, waiting for the extension."
                    : "Catch downloads from Chrome, Edge, Brave, Vivaldi and Opera."
              }
            >
              <Pressable
                className={ext?.connected ? "btn btn--ghost btn--sm" : "btn btn--primary btn--sm"}
                onClick={() => setState({ settingsOpen: false, extensionOpen: true })}
              >
                {ext?.connected ? (
                  <>
                    <span className="live-dot" aria-hidden="true" /> Manage
                  </>
                ) : (
                  "Set up"
                )}
              </Pressable>
            </SettingRow>
            <SettingRow title="Downloads at once" sub="How many files download in parallel; the rest wait in the queue.">
              <Segmented
                label="Downloads at once"
                size="sm"
                value={String(st.maxConcurrent) as "1" | "2" | "3" | "5" | "8"}
                onChange={(v) => actions.updateSettings({ maxConcurrent: Number(v) })}
                options={["1", "2", "3", "5", "8"].map((v) => ({ value: v as "1", label: v }))}
              />
            </SettingRow>
            <SettingRow title="Max connections per file" sub="The engine ramps up only while extra connections still add speed.">
              <Segmented
                label="Max connections"
                size="sm"
                value={String(st.maxConnectionsPerDownload) as "4" | "8" | "16"}
                onChange={(v) => actions.updateSettings({ maxConnectionsPerDownload: Number(v) })}
                options={["4", "8", "16"].map((v) => ({ value: v as "4", label: v }))}
              />
            </SettingRow>
            <SettingRow title="Speed limit" sub="Applied when the limiter in the status bar is on.">
              <Segmented
                label="Speed limit"
                size="sm"
                value={String(Math.round((st.speedLimitBps ?? 20 * MB) / MB)) as "1"}
                onChange={(v) => actions.updateSettings({ speedLimitBps: Number(v) * MB })}
                options={["1", "5", "10", "20", "50"].map((v) => ({ value: v as "1", label: `${v} MB/s` }))}
              />
            </SettingRow>
            <SettingRow title="Keep PC awake while downloading" sub="Only while something is downloading; sleep resumes when idle.">
              <Switch on={st.preventSleep} onChange={(v) => actions.updateSettings({ preventSleep: v })} label="Keep PC awake" />
            </SettingRow>
            <SettingRow title="Start with Windows" sub="Launch minimized to the tray.">
              <Switch on={st.startWithWindows} onChange={(v) => actions.updateSettings({ startWithWindows: v })} label="Start with Windows" />
            </SettingRow>
            <SettingRow title="True black" sub="Pure #000 background for OLED displays.">
              <Switch on={black} onChange={setBlack} label="True black" />
            </SettingRow>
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

export function readBlack(): boolean {
  try {
    return localStorage.getItem("bdm.trueBlack") === "true";
  } catch {
    return false;
  }
}
