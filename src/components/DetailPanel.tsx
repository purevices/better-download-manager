import { useEffect, useMemo, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { getApi, isTauri } from "../lib/api";
import { getState, setState, useStore } from "../lib/store";
import { actions } from "../lib/actions";
import { formatBytes, formatEta, formatFullDate, formatMbps, formatSpeed, hostOf, percent } from "../lib/format";
import { spring } from "../lib/motion";
import type { Download, DownloadDetail, Segment, WifiInfo } from "../lib/types";
import { FileGlyph, Icon } from "./Icons";
import { ProgressBar } from "./ProgressBar";
import { Bytes, Percent } from "./Numbers";
import { Pressable, Segmented } from "./Controls";

type Tab = "general" | "progress" | "connections";
const TABS: { key: Tab; label: string }[] = [
  { key: "general", label: "General" },
  { key: "progress", label: "Progress" },
  { key: "connections", label: "Connections" },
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
  const detail = useDetail(id, tab !== "general");

  return (
    <div className="detail" style={{ height }}>
      <div className="detail__tabs">
        <div className="tabs" role="tablist">
          {TABS.map((t) => (
            <button
              key={t.key}
              type="button"
              role="tab"
              aria-selected={tab === t.key}
              className={`tab${tab === t.key ? " tab--active" : ""}`}
              onClick={() => setTab(t.key)}
            >
              {tab === t.key && <motion.span layoutId="tab-pill" className="tab__pill" transition={spring.snappy} />}
              <span className="tab__label">{t.label}</span>
            </button>
          ))}
        </div>
        <button type="button" className="icon-btn" aria-label="Hide details" title="Hide details (Ctrl+D)" onClick={() => setState({ detailOpen: false })}>
          <Icon.X size={14} />
        </button>
      </div>
      <div className="detail__body">
        <AnimatePresence mode="wait" initial={false}>
          <motion.div
            key={d ? `${tab}` : "none"}
            className="detail__pane"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1, transition: { duration: 0.15 } }}
            exit={{ opacity: 0, transition: { duration: 0.08 } }}
          >
            {!d ? (
              <div className="detail__empty">Select a download to see its details.</div>
            ) : tab === "general" ? (
              <General d={d} />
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
  const pct = percent(d.downloadedBytes, d.totalBytes);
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
        <button type="button" className="general__path" onClick={() => actions.showInFolder(d.id)} title="Show in folder">
          <span className="truncate">{path}</span>
          <Icon.Folder size={13} />
        </button>
        <div className="general__progress">
          <ProgressBar
            value={pct == null ? (d.status === "completed" ? 1 : null) : pct / 100}
            state={active ? "active" : d.status === "completed" ? "done" : d.status === "paused" ? "paused" : d.status === "queued" ? "queued" : "error"}
            height={6}
          />
          <span className="general__pct">{pct == null ? (d.status === "completed" ? "100%" : "—") : <Percent value={pct} />}</span>
          {active && <span className="general__eta num">{formatEta(d.etaSecs)} left</span>}
        </div>
        <div className="facts">
          <Fact label="Downloaded">
            {active ? <Bytes bytes={d.downloadedBytes} /> : formatBytes(d.downloadedBytes)}
            <span className="muted">/ {formatBytes(d.totalBytes)}</span>
          </Fact>
          <Fact label="Speed">{active ? <Bytes bytes={d.speedBps} perSecond /> : <span className="muted">—</span>}</Fact>
          <Fact label="Added">{formatFullDate(d.addedAt)}</Fact>
          <Fact label="Connections">
            <span className="num">{d.connections}</span>
            <span className="muted">{d.resumable ? "· resumable" : "· no resume"}</span>
          </Fact>
          <Fact label="Priority">
            {d.status === "completed" ? (
              <span className="cap">{d.priority}</span>
            ) : (
              <Segmented
                size="sm"
                label="Priority"
                value={d.priority}
                onChange={(p) => actions.setPriority(d.id, p)}
                options={[
                  { value: "low", label: "Low" },
                  { value: "normal", label: "Normal" },
                  { value: "high", label: "High" },
                ]}
              />
            )}
          </Fact>
          <Fact label="Source">
            {d.webPage ? (
              <a className="link" href={d.webPage} target="_blank" rel="noreferrer" title={d.webPage}>
                {hostOf(d.webPage)}
              </a>
            ) : (
              <span className="truncate muted" title={d.url}>
                {hostOf(d.url) || d.url}
              </span>
            )}
          </Fact>
        </div>
      </div>
      <div className="general__actions">
        {d.status === "completed" ? (
          <Pressable className="btn btn--primary btn--sm" onClick={() => actions.open(d.id)}>
            <Icon.Open size={14} /> Open
          </Pressable>
        ) : d.status === "downloading" || d.status === "queued" ? (
          <Pressable className="btn btn--ghost btn--sm" onClick={() => actions.pause(d.id)}>
            <Icon.Pause size={12} /> Pause
          </Pressable>
        ) : d.status === "needs_refresh" ? (
          <Pressable className="btn btn--primary btn--sm" onClick={() => setState({ refreshId: d.id })}>
            <Icon.Link size={14} /> Refresh link
          </Pressable>
        ) : (
          <Pressable className="btn btn--primary btn--sm" onClick={() => actions.resume(d.id)}>
            {d.status === "error" ? <Icon.Retry size={14} /> : <Icon.Play size={12} />} {d.status === "error" ? "Retry" : "Resume"}
          </Pressable>
        )}
        <Pressable className="btn btn--ghost btn--sm" onClick={() => actions.showInFolder(d.id)}>
          <Icon.Folder size={14} /> Folder
        </Pressable>
        <Pressable className="btn btn--ghost btn--sm" onClick={() => actions.copyLink(d.id)}>
          <Icon.Copy size={14} /> Copy link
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
          Pieces
          <span className="muted num">
            {detail ? `${detail.segments.filter((s) => s.state === "active").length} active of ${detail.segments.length} segments` : ""}
          </span>
        </div>
        <div className="piecemap" aria-label="Downloaded pieces">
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
          Speed
          <span className="muted num">peak {formatSpeed(peak)}</span>
        </div>
        <Sparkline values={hist} max={peak} />
        <div className="spark-now">
          {d.status === "downloading" ? <Bytes bytes={d.speedBps} perSecond className="spark-now__val" /> : <span className="muted">Idle</span>}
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
          <stop offset="0" stopColor="#fff" stopOpacity="0.16" />
          <stop offset="1" stopColor="#fff" stopOpacity="0" />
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
          <span>Host</span>
          <span>Address</span>
          <span className="r">Speed</span>
          <span className="r">Received</span>
        </div>
        <div className="conn-scroll">
          <AnimatePresence initial={false}>
            {conns.length === 0 ? (
              <motion.div key="none" className="conn-empty" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>
                {d.status === "downloading" ? "Opening connections…" : "No open connections"}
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
    // Real Wi-Fi throughput is ~0.65–0.7× the negotiated link rate.
    const ceiling = wifi.rxRateMbps * 0.65;
    const using = (globalDown * 8) / 1_000_000;
    const ratio = using / ceiling;
    if (ratio > 0.8)
      verdict = {
        title: "Wi-Fi is the bottleneck",
        body: `You're using ~${Math.round(ratio * 100)}% of what this link can carry. ${
          wifi.band === "2.4" ? "Switching to 5 or 6 GHz, " : ""
        }moving closer to the router, or Ethernet will help more than extra connections.`,
      };
    else if ((wifi.signalQuality ?? 100) < 45)
      verdict = { title: "Weak signal", body: "Signal is low. Moving closer to the router or switching band should raise the link rate." };
    else if (speedBps > 0)
      verdict = { title: "Wi-Fi has headroom", body: "Your link can go faster than this download; the limit is the server or your internet plan." };
  }

  return (
    <div className="wifi">
      <div className="pane-label">
        <span className="wifi__title">
          <Icon.Wifi size={14} /> Network
        </span>
      </div>
      {wifi === undefined ? (
        <div className="skeleton" style={{ width: "70%" }} />
      ) : !wifi || !wifi.connected ? (
        <div className="wifi__wired">
          <div className="strong">Not on Wi-Fi</div>
          <div className="muted">Wired connections give the most consistent speed.</div>
        </div>
      ) : (
        <>
          <div className="wifi__head">
            <div className="wifi__bars" aria-label={`Signal ${wifi.signalQuality}%`}>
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
              <Icon.Down size={12} /> {wifi.rxRateMbps ?? "—"} Mbps link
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
