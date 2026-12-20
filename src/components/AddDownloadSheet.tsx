import { tr } from "../lib/appearance";
import { useEffect, useMemo, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Sheet } from "./Sheet";
import { Pressable, Segmented, Switch } from "./Controls";
import { FileGlyph, Icon } from "./Icons";
import { getApi } from "../lib/api";
import { setState, useStore } from "../lib/store";
import { actions, isMagnet, parseUrls, toast } from "../lib/actions";
import { formatBytes, hostOf } from "../lib/format";
import { spring } from "../lib/motion";
import { useTools } from "../lib/tools";
import type { DownloadKind, Priority, ProbeResult } from "../lib/types";

type Conn = "auto" | "4" | "8" | "16";

export function AddDownloadSheet() {
  const open = useStore((s) => s.addOpen);
  const close = () => setState({ addOpen: false, addPrefill: "" });
  return (
    <Sheet open={open} onClose={close} layoutId="add-download" width={560} label={tr("Add download")}>
      <AddForm onDone={close} />
    </Sheet>
  );
}

function AddForm({ onDone }: { onDone: () => void }) {
  const prefill = useStore((s) => s.addPrefill);
  const settings = useStore((s) => s.settings);
  const tools = useTools(true);
  const [text, setText] = useState(prefill);
  const [kind, setKind] = useState<DownloadKind>(() =>
    /^magnet:/i.test(prefill) ? "torrent" : /\.(?:m3u8|mpd)(?:[?#]|$)/i.test(prefill) ? "media" : "http"
  );
  const [picked, setPicked] = useState("");
  const media = kind === "media";
  const torrent = kind === "torrent";
  const file = kind === "http";
  const toolMissing = media && (!tools?.ytDlp || !tools?.ffmpeg);
  const blocked = toolMissing || (torrent && (!tools?.torrents || !settings?.allowTorrents));
  const selectKind = (value: DownloadKind) => {
    if (picked && text === picked) setText("");
    setPicked("");
    setKind(value);
  };
  const chooseTorrent = async () => {
    try {
      const url = await (await getApi()).pickTorrent();
      if (url) { setText(url); setPicked(url); }
    } catch (e) {
      toast({ kind: "error", title: tr("Couldn’t open the torrent file"), body: String(e) });
    }
  };
  const [name, setName] = useState("");
  const [override, setDir] = useState("");
  const [hash, setHash] = useState("");
  const [limit, setLimit] = useState("");
  const [priority, setPriority] = useState<Priority>("normal");
  const [conn, setConn] = useState<Conn>("auto");
  const [paused, setPaused] = useState(false);
  const [probe, setProbe] = useState<ProbeResult | null>(null);
  const [probing, setProbing] = useState(false);
  const [probeErr, setProbeErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const inputRef = useRef<HTMLTextAreaElement>(null);

  const urls = useMemo(() => torrent && picked && text === picked ? [picked] : parseUrls(text, torrent), [text, torrent, picked]);
  const rejected = text.trim() && text.trim().split(/\s+/).length !== urls.length;
  const isStream = file && urls.length === 1 && /\.(?:m3u8|mpd)(?:[?#]|$)/i.test(urls[0]);
  const single = urls.length === 1 ? urls[0] : null;

  const dir = override || (media && settings?.categoryDirs.video) || (probe && settings?.categoryDirs[probe.category]) || settings?.downloadDir || "";
  const invalidHash = file && single && hash.trim() && !/^(?:[a-f0-9]{64}|[a-f0-9]{128})$/i.test(hash.trim());
  const invalidLimit = !!limit && (!Number.isFinite(Number(limit)) || Number(limit) < (torrent ? 0.015625 : 0.001) || Number(limit) > 100000);
  const disabled = !urls.length || !!rejected || blocked || !!invalidHash || invalidLimit || busy;

  useEffect(() => {
    const t = setTimeout(() => inputRef.current?.focus(), 60);
    return () => clearTimeout(t);
  }, []);

  useEffect(() => {
    setProbe(null);
    setProbeErr(null);
    setName("");
    setHash("");
    if (!single || !file) return;
    let cancelled = false;
    setProbing(true);
    const t = setTimeout(async () => {
      try {
        const r = await (await getApi()).probeUrl(single, null);
        if (!cancelled) {
          setProbe(r);
          setName(r.fileName);
        }
      } catch (e) {
        if (!cancelled) setProbeErr(String(e instanceof Error ? e.message : e));
      } finally {
        if (!cancelled) setProbing(false);
      }
    }, 350);
    return () => {
      cancelled = true;
      clearTimeout(t);
      setProbing(false);
    };
  }, [single, kind, file]);

  const submit = async () => {
    if (disabled) return;
    setBusy(true);
    const failed: string[] = [];
    let ok = 0;
    for (const url of urls) {
      try {
        await (await getApi()).addDownload({
          kind,
          url,
          fileName: single && name.trim() && name.trim() !== probe?.fileName ? name.trim() : null,
          saveDir: override || null,
          expectedChecksum: file && single && hash.trim() ? hash.trim() : null,
          speedLimitBps: limit ? Math.max(1, Math.round(Number(limit) * 1048576)) : null,
          headers: null,
          referrer: null,
          startPaused: paused,
          priority,
          connections: !file || conn === "auto" ? null : Number(conn),
        });
        ok++;
      } catch (e) {
        failed.push(url);
        toast({ kind: "error", title: tr("Couldn't add download"), body: `${hostOf(url)}: ${e instanceof Error ? e.message : e}` });
      }
    }
    setBusy(false);
    if (ok > 1) toast({ kind: "info", title: tr("Added {count} downloads", { count: ok }) }, 2400);
    if (!failed.length) onDone();
    else if (ok) setText(failed.join("\n"));
  };

  const browse = async () => {
    const picked = await (await getApi()).pickFolder(dir);
    if (picked) setDir(picked);
  };

  return (
    <form
      className="add add--transfer"
      onSubmit={(e) => {
        e.preventDefault();
        submit();
      }}
    >
      <div className="sheet__header">
        <div className="sheet__title">{tr("Add download")}</div>
        <button type="button" className="icon-btn" onClick={onDone} aria-label={tr("Close")}>
          <Icon.X size={15} />
        </button>
      </div>

      <Segmented label={tr("Download type")} value={kind} onChange={selectKind} options={[
        { value: "http", label: tr("File") }, { value: "media", label: tr("Video") }, { value: "torrent", label: "BitTorrent" },
      ]} />
      <div className="transfer-body">
      {torrent && <div className="source-note">
        <p className="hint">{tools?.torrents === false ? tr("BitTorrent is unavailable in this build.") :
          tr("Peers and trackers can see your IP address. Sharing is off by default.")}</p>
        {tools?.torrents && !settings?.allowTorrents
          ? <Pressable className="btn btn--ghost btn--sm" onClick={() => actions.updateSettings({ allowTorrents: true })}>{tr("Enable BitTorrent")}</Pressable>
          : tools?.torrents && <Pressable className="btn btn--ghost btn--sm" onClick={chooseTorrent}>{tr("Open .torrent")}</Pressable>}
      </div>}
      {media && <p className="hint">{toolMissing && tools
        ? tr("Video needs yt-dlp and FFmpeg 7 or newer. Add them to PATH or the tools folder beside the app.")
        : tr("Save a finished video as MKV. Supports public video pages and unencrypted HLS or DASH links.")}</p>}
      <label className="field">
        <span className="field__label">{torrent ? tr("Magnet link or torrent URL") : tr("Links")}</span>
        <textarea
          ref={inputRef}
          className="input input--area"
          value={text}
          dir="ltr"
          placeholder={torrent ? "magnet:?xt=urn:btih:… · https://…" : tr("Paste one or more links — https://…")}
          spellCheck={false}
          rows={urls.length > 1 ? 4 : 2}
          onChange={(e) => {
            const next = e.target.value;
            setText(next);
            if (isMagnet(next.trim()) || /^magnet:\?/i.test(next.trim())) setKind("torrent");
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              submit();
            }
          }}
        />
      </label>

      {rejected && <p className="hint" role="alert">{torrent ? tr("Use a BitTorrent v1 magnet or an HTTP link to a torrent file.") : tr("Use HTTP or HTTPS links without embedded credentials. Check each link.")}</p>}
      {isStream && <div className="source-note">
        <p className="hint">{tr("This link points to a playlist. File saves the playlist itself.")}</p>
        <Pressable className="btn btn--ghost btn--sm" onClick={() => selectKind("media")}>{tr("Save video")}</Pressable>
      </div>}
      <AnimatePresence mode="popLayout" initial={false}>
        {single && file && (
          <motion.div
            key="probe"
            className="probe-card"
            layout
            initial={{ opacity: 0, y: -6 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -4, transition: { duration: 0.12 } }}
            transition={spring.smooth}
          >
            <div className="probe-card__glyph">
              <FileGlyph category={probe?.category ?? "other"} size={22} />
            </div>
            <div className="probe-card__main">
              {probing && !probe ? (
                <>
                  <div className="skeleton" style={{ width: "62%" }} />
                  <div className="skeleton skeleton--sm" style={{ width: "34%" }} />
                </>
              ) : probeErr ? (
                <>
                  <div className="probe-card__err">
                    <Icon.Alert size={14} /> {probeErr}
                  </div>
                  <div className="probe-card__meta">{tr("You can still add it. BDM will try again.")}</div>
                </>
              ) : (
                <>
                  <input className="input input--bare" value={name} onChange={(e) => setName(e.target.value)} spellCheck={false} aria-label={tr("File name")} />
                  <div className="probe-card__meta">
                    <span className="num">{formatBytes(probe?.totalBytes ?? null)}</span>
                    <span className="dot" />
                    <span>{hostOf(probe?.finalUrl ?? single)}</span>
                    {probe && (
                      <span className={`tag${probe.resumable ? "" : " tag--muted"}`}>{probe.resumable ? tr("Resumable") : tr("No resume")}</span>
                    )}
                  </div>
                </>
              )}
            </div>
          </motion.div>
        )}
        {single && !file && <label className="field">
          <span className="field__label">{torrent ? tr("Folder name") : tr("File name")}</span>
          <input className="input" value={name} placeholder={tr("Detect automatically")} onChange={(e) => setName(e.target.value)} spellCheck={false} />
        </label>}
        {urls.length > 1 && (
          <motion.div key="multi" className="probe-card probe-card--multi" layout initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={spring.smooth}>
            <span className="num">{urls.length}</span> {tr("links ready · names are detected automatically")}
          </motion.div>
        )}
      </AnimatePresence>

      <div className="field">
        <span className="field__label">{tr("Save to")}</span>
        <div className="path-row">
          <div className="input input--path" title={dir}>
            <Icon.Folder size={14} />
            <span className="truncate">{!override && urls.length > 1 && Object.keys(settings?.categoryDirs ?? {}).length ? tr("Automatic by file type") : dir || tr("Default folder")}</span>
          </div>
          <Pressable className="btn btn--ghost" onClick={browse}>
            {tr("Browse")}
          </Pressable>
        </div>
      </div>

      <div className={file ? "add__grid" : "add__grid add__grid--single"}>
        <div className="field">
          <span className="field__label">{tr("Priority")}</span>
          <Segmented
            label={tr("Priority")}
            value={priority}
            onChange={setPriority}
            options={[
              { value: "low", label: tr("Low") },
              { value: "normal", label: tr("Normal") },
              { value: "high", label: tr("High") },
            ]}
          />
        </div>
        {file && <div className="field">
          <span className="field__label">{tr("Connections")}</span>
          <Segmented
            label={tr("Connections")}
            value={conn}
            onChange={setConn}
            options={[
              { value: "auto", label: tr("Auto"), title: tr("Add connections only while they improve speed") },
              { value: "4", label: "4" },
              { value: "8", label: "8" },
              { value: "16", label: "16" },
            ]}
          />
        </div>}
      </div>

      <details className="advanced">
        <summary>{file && single ? tr("Speed limit and checksum") : tr("Speed limit")}</summary>
        <label className="field">
          <span className="field__label">{tr("Limit per file (MB/s)")}</span>
          <input type="number" min={torrent ? "0.015625" : "0.001"} max="100000" step="any" className="input" value={limit} placeholder={tr("No limit")} onChange={(e) => setLimit(e.target.value)} />
        </label>
        {invalidLimit && <span className="hint" role="alert">{torrent ? tr("Use at least 0.015625 MB/s (16 KB/s).") : tr("Enter a limit between 0.001 and 100000 MB/s.")}</span>}
        {file && single && <label className="field">
          <span className="field__label">{tr("Expected checksum")}</span>
          <input className="input" dir="ltr" value={hash} placeholder={tr("Paste a SHA-256 or SHA-512 checksum")} spellCheck={false} onChange={(e) => setHash(e.target.value)} />
          {invalidHash && <span className="hint" role="alert">{tr("Use 64 or 128 hexadecimal characters.")}</span>}
        </label>}
      </details>
      </div>
      <div className="sheet__footer">
        <label className="inline-switch">
          <Switch on={paused} onChange={setPaused} label={tr("Start paused")} size="sm" />
          <span>{tr("Start paused")}</span>
        </label>
        <div className="sheet__actions">
          <Pressable className="btn btn--ghost" onClick={onDone}>
            {tr("Cancel")}
          </Pressable>
          <Pressable className="btn btn--primary" type="submit" disabled={disabled}>
            <Icon.Down size={15} />
            {urls.length > 1 ? tr("Download {count}", { count: urls.length }) : tr("Download")}
          </Pressable>
        </div>
      </div>
    </form>
  );
}
