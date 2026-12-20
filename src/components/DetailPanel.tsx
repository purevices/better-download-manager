import { tr } from "../lib/appearance";
import { useEffect, useMemo, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { getApi, isTauri } from "../lib/api";
import { getState, setState, useStore } from "../lib/store";
import { actions } from "../lib/actions";
import { formatBytes, formatEta, formatFullDate, formatMbps, formatSpeed, hostOf, checksumWarning, downloadPercent } from "../lib/format";
import { spring } from "../lib/motion";
import type { Download, DownloadDetail, Segment, WifiInfo } from "../lib/types";
import { FileGlyph, Icon } from "./Icons";
import { ProgressBar } from "./ProgressBar";
import { Bytes, Percent } from "./Numbers";
import { Pressable, Segmented, navigateGroup } from "./Controls";

type Tab = "file" | "general" | "progress" | "connections";
const TABS: { key: Tab; label: string }[] = [
  { key: "general", label: "General" },
  { key: "progress", label: "Progress" },
  { key: "connections", label: "Connections" },
  { key: "file", label: "File" },
];

/** Browser-only preview hook: `?demo=progress` / `?demo=connections` opens that tab. */
function initialTab(): Tab {
  if (isTauri) return "general";
  const demo = new URLSearchParams(location.search).get("demo");
  return demo === "progress" || demo === "connections" ? demo : "general";
}

function useDetail(id: string | null, enabled: boolean) {
  const [detail, setDetail] = useState<DownloadDetail | null>(null);
  useEffect(() => {
    setDetail(null);
    if (!id || !enabled) return;
    let alive = true;
    const tick = async () => {
      try {
        const d = await (await getApi()).getDetail(id);
        if (alive) setDetail(d);
      } catch {
        /* download may have been removed */
      }
    };
    tick();
    const t = setInterval(tick, 250);
    return () => {
      alive = false;
      clearInterval(t);
    };
  }, [id, enabled]);
  return detail;
}

/** Rolling speed history for the focused download, sampled from the store at 4 Hz. */
function useSpeedHistory(id: string | null, n = 90) {
  const [hist, setHist] = useState<number[]>([]);
  useEffect(() => {
    setHist([]);
    if (!id) return;
    const t = setInterval(() => {
      const d = getState().downloads[id];
      setHist((h) => [...h.slice(-(n - 1)), d && d.status === "downloading" ? d.speedBps : 0]);
    }, 250);
    return () => clearInterval(t);
  }, [id, n]);
  return hist;
}

export function DetailPanel({ height }: { height: number }) {
  const id = useStore((s) => s.focusedId);
  const d = useStore((s) => (s.focusedId ? s.downloads[s.focusedId] : undefined));
  const [tab, setTab] = useState<Tab>(initialTab);
  const detail = useDetail(id, tab === "progress" || tab === "connections");

  return (
    <div className="detail" style={{ height }}>
      <div className="detail__tabs">
        <div className="tabs" role="tablist">
          {TABS.map((t) => (
            <button
              key={t.key}
              type="button"
              role="tab"
              id={"tab-" + t.key}
              aria-controls="detail-content"
              tabIndex={tab === t.key ? 0 : -1}
              onKeyDown={navigateGroup}
              aria-selected={tab === t.key}
              className={`tab${tab === t.key ? " tab--active" : ""}`}
              onClick={() => setTab(t.key)}
            >
              {tab === t.key && <motion.span layoutId="tab-pill" className="tab__pill" transition={spring.snappy} />}
              <span className="tab__label">{tr(t.label)}</span>
            </button>
          ))}
        </div>
        <button type="button" className="icon-btn" aria-label={tr("Hide details")} title={tr("Hide details (Ctrl+D)")} onClick={() => setState({ detailOpen: false })}>
          <Icon.X size={14} />
        </button>
      </div>
      <div className="detail__body" role="tabpanel" id="detail-content" aria-labelledby={"tab-" + tab}>
        <AnimatePresence mode="wait" initial={false}>
          <motion.div
            key={d ? `${tab}` : "none"}
            className="detail__pane"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1, transition: { duration: 0.15 } }}
            exit={{ opacity: 0, transition: { duration: 0.08 } }}
          >
            {!d ? (
              <div className="detail__empty">{tr("Select a download to see its details.")}</div>
            ) : tab === "file" ? (
              <FileOptions key={d.id} d={d} />
            ) : tab === "general" ? (
              <General d={d} />
            ) : d.kind === "torrent" || d.kind === "media" ? (
              <TransportDetails d={d} />
            ) : tab === "progress" ? (
              <ProgressTab d={d} detail={detail} />
            ) : (
              <ConnectionsTab d={d} detail={detail} />
            )}
          </motion.div>
        </AnimatePresence>
      </div>
    </div>
  );
}

function General({ d }: { d: Download }) {
  const pct = downloadPercent(d);
  const active = d.status === "downloading";
  const path = `${d.saveDir}${d.saveDir.endsWith("\\") ? "" : "\\"}${d.fileName}`;
  return (
    <div className="general">
      <motion.div className="general__tile" key={d.id} initial={{ scale: 0.92, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} transition={spring.smooth}>
        <FileGlyph category={d.category} size={34} />
        <span className="general__ext">{d.fileName.split(".").pop()?.slice(0, 4).toUpperCase()}</span>
      </motion.div>
      <div className="general__main">
        <div className="general__name" title={d.fileName}>
          {d.fileName}
        </div>
        <button type="button" className="general__path" onClick={() => actions.showInFolder(d.id)} title={tr("Show in folder")}>
          <span className="truncate">{path}</span>
          <Icon.Folder size={13} />
        </button>
        {checksumWarning(d) && d.status === "completed" && <p className="status-label--error">{tr("Checksum mismatch. Verify the file before opening.")}</p>}
        {d.retryAt && <p className="hint">{d.error} {tr("· Retry")} {d.retryCount} {tr("at")} {new Date(d.retryAt).toLocaleTimeString()}</p>}
        {d.status === "queued" && !d.retryAt && <ScheduleNote />}
        <div className="general__progress">
          <ProgressBar
            value={pct == null ? (d.status === "completed" ? 1 : null) : pct / 100}
            state={active ? "active" : d.status === "completed" ? "done" : d.status === "paused" ? "paused" : d.status === "queued" ? "queued" : "error"}
            height={6}
          />
          <span className="general__pct">{pct == null ? (d.status === "completed" ? "100%" : "—") : <Percent value={pct} />}</span>
          {active && <span className="general__eta num">{formatEta(d.etaSecs)} {tr("left")}</span>}
        </div>
        <div className="facts">
          <Fact label={tr("Downloaded")}>
            <bdi dir="ltr">
              {active ? <Bytes bytes={d.downloadedBytes} /> : formatBytes(d.downloadedBytes)}
              <span className="muted"> / {formatBytes(d.totalBytes)}</span>
            </bdi>
          </Fact>
          <Fact label={tr("Speed")}>{active ? <Bytes bytes={d.speedBps} perSecond /> : <span className="muted">—</span>}</Fact>
          <Fact label={tr("Added")}>{formatFullDate(d.addedAt)}</Fact>
          <Fact label={d.kind === "torrent" ? tr("Peers") : tr("Connections")}>
            <span className="num">{d.connections}</span>
            <span className="muted">{d.resumable ? tr("· resumable") : tr("· no resume")}</span>
          </Fact>
          <Fact label={tr("Priority")}>
            {d.status === "completed" ? (
              <span className="cap">{tr(d.priority[0].toUpperCase() + d.priority.slice(1))}</span>
            ) : (
              <Segmented
                size="sm"
                label={tr("Priority")}
                value={d.priority}
                onChange={(p) => actions.setPriority(d.id, p)}
                options={[
                  { value: "low", label: tr("Low") },
                  { value: "normal", label: tr("Normal") },
                  { value: "high", label: tr("High") },
                ]}
              />
            )}
          </Fact>
          <Fact label={tr("Source")}>
            {d.webPage ? (
              <a className="link" href={d.webPage} target="_blank" rel="noreferrer" title={d.webPage}>
                {hostOf(d.webPage)}
              </a>
            ) : (
              <span className="truncate muted" title={d.url}>
                {d.kind === "torrent" ? "BitTorrent" : hostOf(d.url) || d.url}
              </span>
            )}
          </Fact>
        </div>
      </div>
      <div className="general__actions">
        {d.status === "completed" ? (
          <Pressable className="btn btn--primary btn--sm" onClick={() => actions.open(d.id)}>
            <Icon.Open size={14} /> {tr("Open")}
          </Pressable>
        ) : ["downloading", "queued", "probing", "verifying"].includes(d.status) ? (
          <Pressable className="btn btn--ghost btn--sm" onClick={() => actions.pause(d.id)}>
            <Icon.Pause size={12} /> {tr("Pause")}
          </Pressable>
        ) : d.status === "needs_refresh" ? (
          <Pressable className="btn btn--primary btn--sm" onClick={() => setState({ refreshId: d.id })}>
            <Icon.Link size={14} /> {tr("Refresh link")}
          </Pressable>
        ) : (
          <Pressable className="btn btn--primary btn--sm" onClick={() => actions.resume(d.id)}>
            {d.status === "error" ? <Icon.Retry size={14} /> : <Icon.Play size={12} />} {d.status === "error" ? tr("Retry") : tr("Resume")}
          </Pressable>
        )}
        <Pressable className="btn btn--ghost btn--sm" onClick={() => actions.showInFolder(d.id)}>
          <Icon.Folder size={14} /> {tr("Folder")}
        </Pressable>
        <Pressable className="btn btn--ghost btn--sm" onClick={() => actions.copyLink(d.id)}>
          <Icon.Copy size={14} /> {tr("Copy link")}
        </Pressable>
      </div>
    </div>
  );
}

function Fact({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="fact">
      <div className="fact__label">{label}</div>
      <div className="fact__value">{children}</div>
    </div>
  );
}

// ---- Progress tab: monochrome piece map + speed sparkline ------------------------

const CELLS = 240;

function cellFill(segments: Segment[], total: number): { fill: number[]; hot: boolean[] } {
  const fill = new Array<number>(CELLS).fill(0);
  const hot = new Array<boolean>(CELLS).fill(false);
  const per = total / CELLS;
  for (const s of segments) {
    const doneEnd = s.start + s.downloaded; // exclusive
    // fill the cells covered by [s.start, doneEnd)
    let a = s.start;
    while (a < doneEnd) {
      const ci = Math.min(CELLS - 1, Math.floor(a / per));
      const cellEnd = Math.min(doneEnd, (ci + 1) * per);
      if (cellEnd <= a) break; // float safety
      fill[ci] += (cellEnd - a) / per;
      a = cellEnd;
    }
    if (s.state === "active" && doneEnd <= s.end) hot[Math.min(CELLS - 1, Math.floor(doneEnd / per))] = true;
  }
  return { fill: fill.map((f) => Math.min(1, f)), hot };
}

function ProgressTab({ d, detail }: { d: Download; detail: DownloadDetail | null }) {
  const hist = useSpeedHistory(d.id);
  const map = useMemo(() => {
    if (d.status === "completed") return { fill: new Array(CELLS).fill(1), hot: new Array(CELLS).fill(false) };
    if (!detail || !d.totalBytes || detail.download.id !== d.id) return null;
    return cellFill(detail.segments, d.totalBytes);
  }, [detail, d.totalBytes, d.status, d.id]);
  const peak = Math.max(1, ...hist);

  return (
    <div className="progress-tab">
      <div className="piecemap-wrap">
        <div className="pane-label">
          {tr("Pieces")}
          <span className="muted num">
            {detail ? tr("{active} active of {count} segments", { active: detail.segments.filter((s) => s.state === "active").length, count: detail.segments.length }) : ""}
          </span>
        </div>
        <div className="piecemap" aria-label={tr("Downloaded pieces")}>
          {Array.from({ length: CELLS }, (_, i) => {
            const f = map?.fill[i] ?? 0;
            return (
              <span
                key={i}
                className={`cell${map?.hot[i] ? " cell--hot" : ""}`}
                style={{ ["--f" as string]: f.toFixed(2) }}
              />
            );
          })}
        </div>
      </div>
      <div className="spark-wrap">
        <div className="pane-label">
          {tr("Speed")}
          <span className="muted num">{tr("peak")} {formatSpeed(peak)}</span>
        </div>
        <Sparkline values={hist} max={peak} />
        <div className="spark-now">
          {d.status === "downloading" ? <Bytes bytes={d.speedBps} perSecond className="spark-now__val" /> : <span className="muted">{tr("Idle")}</span>}
          {d.status === "downloading" && <span className="muted num">{formatMbps(d.speedBps)}</span>}
        </div>
      </div>
    </div>
  );
}

function Sparkline({ values, max }: { values: number[]; max: number }) {
  const w = 320;
  const h = 72;
  const n = 90;
  const pts = values.map((v, i) => [w - (values.length - 1 - i) * (w / (n - 1)), h - 4 - (v / max) * (h - 12)] as const);
  const line = pts.map((p, i) => `${i ? "L" : "M"}${p[0].toFixed(1)},${p[1].toFixed(1)}`).join(" ");
  const area = pts.length ? `${line} L${pts[pts.length - 1][0]},${h} L${pts[0][0]},${h} Z` : "";
  return (
    <svg className="spark" viewBox={`0 0 ${w} ${h}`} preserveAspectRatio="none" aria-hidden="true">
      <defs>
        <linearGradient id="spark-fill" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="var(--fill-inverse)" stopOpacity="0.16" />
          <stop offset="1" stopColor="var(--fill-inverse)" stopOpacity="0" />
        </linearGradient>
      </defs>
      {[0.25, 0.5, 0.75].map((g) => (
        <line key={g} x1="0" x2={w} y1={h * g} y2={h * g} className="spark__grid" />
      ))}
      {area && <path d={area} fill="url(#spark-fill)" />}
      {line && <path d={line} className="spark__line" vectorEffect="non-scaling-stroke" />}
      {pts.length > 0 && <circle cx={pts[pts.length - 1][0] - 2} cy={pts[pts.length - 1][1]} r="2.5" className="spark__dot" />}
    </svg>
  );
}

// ---- Connections tab: live connections + honest Wi-Fi diagnosis --------------------

function ConnectionsTab({ d, detail }: { d: Download; detail: DownloadDetail | null }) {
  const conns = detail && detail.download.id === d.id ? detail.connections : [];
  const max = Math.max(1, ...conns.map((c) => c.speedBps));
  return (
    <div className="conn-tab">
      <div className="conn-list">
        <div className="conn-row conn-row--head">
          <span>#</span>
          <span>{tr("Host")}</span>
          <span>{tr("Address")}</span>
          <span className="r">{tr("Speed")}</span>
          <span className="r">{tr("Received")}</span>
        </div>
        <div className="conn-scroll">
          <AnimatePresence initial={false}>
            {conns.length === 0 ? (
              <motion.div key="none" className="conn-empty" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>
                {d.status === "downloading" ? tr("Opening connections…") : tr("No open connections")}
              </motion.div>
            ) : (
              conns.map((c) => (
                <motion.div
                  key={c.id}
                  className="conn-row"
                  layout
                  initial={{ opacity: 0, y: -4 }}
                  animate={{ opacity: 1, y: 0 }}
                  exit={{ opacity: 0, transition: { duration: 0.1 } }}
                  transition={spring.smooth}
                >
                  <span className="num muted">{c.id + 1}</span>
                  <span className="truncate">{c.host}</span>
                  <span className="truncate num muted">{c.remoteAddr ?? "—"}</span>
                  <span className="r conn-speed">
                    <span className="conn-meter">
                      <motion.span className="conn-meter__fill" animate={{ scaleX: c.speedBps / max }} transition={spring.progress} />
                    </span>
                    <span className="num">{formatSpeed(c.speedBps)}</span>
                  </span>
                  <span className="r num muted">{formatBytes(c.bytes)}</span>
                </motion.div>
              ))
            )}
          </AnimatePresence>
        </div>
      </div>
      <WifiCard speedBps={d.status === "downloading" ? d.speedBps : 0} />
    </div>
  );
}

function useWifi() {
  const [wifi, setWifi] = useState<WifiInfo | null | undefined>(undefined);
  const alive = useRef(true);
  useEffect(() => {
    alive.current = true;
    const tick = async () => {
      try {
        const w = await (await getApi()).getWifiInfo();
        if (alive.current) setWifi(w);
      } catch {
        if (alive.current) setWifi(null);
      }
    };
    tick();
    const t = setInterval(tick, 3000);
    return () => {
      alive.current = false;
      clearInterval(t);
    };
  }, []);
  return wifi;
}

function WifiCard({ speedBps }: { speedBps: number }) {
  const wifi = useWifi();
  const globalDown = useStore((s) => s.globalDownBps);
  const bars = wifi?.signalQuality != null ? Math.ceil((wifi.signalQuality / 100) * 4) : 0;

  let verdict: { title: string; body: string } | null = null;
  if (wifi && wifi.connected && wifi.rxRateMbps) {
    // A negotiated PHY rate includes protocol overhead. Compare it with
    // current traffic as a hint, never as a measured bandwidth ceiling.
    const ceiling = wifi.rxRateMbps;
    const using = (globalDown * 8) / 1_000_000;
    const ratio = using / ceiling;
    if (ratio > 0.55 && ratio <= 1)
      verdict = {
        title: tr("Wi-Fi may be limiting speed"),
        body: tr("Downloads are using about {percent}% of the reported link rate. Try moving closer to the router or using Ethernet.", { percent: Math.round(ratio * 100) }) + (wifi.band === "2.4" ? " " + tr("You can also try 5 or 6 GHz.") : ""),
      };
    else if ((wifi.signalQuality ?? 100) < 45)
      verdict = { title: tr("Weak signal"), body: tr("Signal is low. Moving closer to the router or switching band should raise the link rate.") };
    else if (speedBps > 0)
      verdict = { title: tr("Wi-Fi has headroom"), body: tr("This download uses part of the reported link rate. Server load, network traffic and speed limits can affect it.") };
  }

  return (
    <div className="wifi">
      <div className="pane-label">
        <span className="wifi__title">
          <Icon.Wifi size={14} /> {tr("Network")}
        </span>
      </div>
      {wifi === undefined ? (
        <div className="skeleton" style={{ width: "70%" }} />
      ) : !wifi || !wifi.connected ? (
        <div className="wifi__wired">
          <div className="strong">{tr("Not on Wi-Fi")}</div>
          <div className="muted">{tr("Wired connections give the most consistent speed.")}</div>
        </div>
      ) : (
        <>
          <div className="wifi__head">
            <div className="wifi__bars" aria-label={tr("Signal {percent}%", { percent: wifi.signalQuality ?? 0 })}>
              {[1, 2, 3, 4].map((b) => (
                <motion.span key={b} className="wifi__bar" animate={{ opacity: b <= bars ? 1 : 0.18 }} style={{ height: 4 + b * 3 }} transition={spring.smooth} />
              ))}
            </div>
            <div>
              <div className="strong truncate">{wifi.ssid ?? "Wi-Fi"}</div>
              <div className="muted num">
                {[wifi.phy, wifi.band ? `${wifi.band} GHz` : null, wifi.rssiDbm != null ? `${wifi.rssiDbm} dBm` : null].filter(Boolean).join(" · ")}
              </div>
            </div>
          </div>
          <div className="wifi__rates num">
            <span>
              <Icon.Down size={12} /> {wifi.rxRateMbps ?? "—"} {tr("Mbps link")}
            </span>
            <span className="muted">
              <Icon.Up size={12} /> {wifi.txRateMbps ?? "—"}
            </span>
          </div>
          {verdict && (
            <div className="wifi__verdict">
              <div className="strong">{verdict.title}</div>
              <div className="muted">{verdict.body}</div>
            </div>
          )}
        </>
      )}
    </div>
  );
}

function ScheduleNote() {
  const schedule = useStore((s) => s.settings?.schedule);
  if (!schedule) return null;
  const time = (n: number) => [Math.floor(n / 60), n % 60].map((v) => String(v).padStart(2, "0")).join(":");
  return <p className="hint">{tr("Daily download window ·")} {time(schedule.start)} – {time(schedule.stop)}</p>;
}

function TransportDetails({ d }: { d: Download }) {
  const peers = d.kind === "torrent";
  return <div className="file-options">
    <strong>{peers ? "BitTorrent" : tr("Video")}</strong>
    <p className="hint">{peers ? tr("Each piece is checked against the torrent before the folder is published.") :
      tr("Fragments are downloaded in parallel and combined locally into an MKV file.")}</p>
    <div className="facts">
      <Fact label={peers ? tr("Peers") : tr("Connections")}>{d.connections}</Fact>
      {!peers && <Fact label={tr("Fragments")}>{d.fragmentsDone ?? 0} / {d.fragmentCount ?? "—"}</Fact>}
      <Fact label={tr("Downloaded")}>{formatBytes(d.downloadedBytes)}</Fact>
      <Fact label={tr("Speed")}>{formatSpeed(d.speedBps)}</Fact>
      {peers && <Fact label={tr("Uploaded")}>{formatBytes(d.uploadedBytes ?? 0)}</Fact>}
      {peers && <Fact label={tr("Upload speed")}>{formatSpeed(d.uploadSpeedBps ?? 0)}</Fact>}
    </div>
    {d.seeding && <Pressable className="btn btn--ghost btn--sm" onClick={() => actions.pause(d.id)}>{tr("Stop sharing")}</Pressable>}
    {d.error && <p className="status-label--error">{d.error}</p>}
  </div>;
}

function FileOptions({ d }: { d: Download }) {
  const [expected, setExpected] = useState(d.expectedChecksum || d.serverChecksum || "");
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState(false);
  const [rate, setRate] = useState(d.speedLimitBps ? String(d.speedLimitBps / 1048576) : "");
  const done = d.status === "completed";
  const save = async () => {
    setBusy(true);
    setMessage("");
    try {
      const api = await getApi();
      if (done) {
        await api.verifyDownload(d.id, expected.trim());
        setMessage(tr("Verified against the supplied checksum."));
      } else {
        await api.setFileLimit(d.id, rate ? Math.round(Number(rate) * 1048576) : null);
        setMessage(tr("Speed limit saved."));
      }
    } catch (e) {
      setMessage(String(e));
    } finally {
      setBusy(false);
    }
  };
  if (done && d.kind === "torrent") return <TransportDetails d={d} />;
  return <div className="file-options">
    <label className="field">
      <span className="field__label">{done ? tr("Verify this file against SHA-256 or SHA-512") : tr("Speed limit for this file (MB/s)")}</span>
      <div className="path-row">
        {done ? <input className="input" dir="ltr" value={expected} onChange={(e) => { setExpected(e.target.value); setMessage(""); }} spellCheck={false} placeholder={tr("Paste expected checksum")} /> :
          <input type="number" min={d.kind === "torrent" ? "0.015625" : "0.001"} step="any" className="input" placeholder={tr("No limit")} value={rate} onChange={(e) => { setRate(e.target.value); setMessage(""); }} />}
        <Pressable className="btn btn--primary" disabled={busy || (done ? !expected.trim() : !!rate && !(Number(rate) >= (d.kind === "torrent" ? 0.015625 : 0.001) && Number(rate) <= 100000))} onClick={save}>
          {busy ? tr("Working…") : done ? tr("Verify") : tr("Apply")}
        </Pressable>
      </div>
    </label>
    {message && <div role="status">{message}</div>}
    {d.expectedChecksum && <div>{tr("Expected")} <code>{d.expectedChecksum}</code></div>}
    {d.serverChecksum && <div>{tr("Server")} <code>{d.serverChecksum}</code></div>}
    {d.checksum && <div>{tr("Calculated")} <code>{d.checksum}</code></div>}
    {checksumWarning(d) &&
      <p className="status-label--error">{tr("The checksum differs. Verify with the publisher before opening.")}</p>}
  </div>;
}
