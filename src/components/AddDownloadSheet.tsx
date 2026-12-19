import { useEffect, useMemo, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Sheet } from "./Sheet";
import { Pressable, Segmented, Switch } from "./Controls";
import { FileGlyph, Icon } from "./Icons";
import { getApi } from "../lib/api";
import { setState, useStore } from "../lib/store";
import { toast } from "../lib/actions";
import { formatBytes, hostOf } from "../lib/format";
import { spring } from "../lib/motion";
import type { Priority, ProbeResult } from "../lib/types";

type Conn = "auto" | "4" | "8" | "16";

export function AddDownloadSheet() {
  const open = useStore((s) => s.addOpen);
  const close = () => setState({ addOpen: false, addPrefill: "" });
  return (
    <Sheet open={open} onClose={close} layoutId="add-download" width={560} label="Add download">
      <AddForm onDone={close} />
    </Sheet>
  );
}

function parseUrls(text: string): string[] {
  return text
    .split(/[\s\n]+/)
    .map((t) => t.trim())
    .filter((t) => /^(https?|ftp):\/\/\S+$/i.test(t));
}

function AddForm({ onDone }: { onDone: () => void }) {
  const prefill = useStore((s) => s.addPrefill);
  const settings = useStore((s) => s.settings);
  const [text, setText] = useState(prefill);
  const [name, setName] = useState("");
  const [dir, setDir] = useState(settings?.downloadDir ?? "");
  const [priority, setPriority] = useState<Priority>("normal");
  const [conn, setConn] = useState<Conn>("auto");
  const [paused, setPaused] = useState(false);
  const [probe, setProbe] = useState<ProbeResult | null>(null);
  const [probing, setProbing] = useState(false);
  const [probeErr, setProbeErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const inputRef = useRef<HTMLTextAreaElement>(null);

  const urls = useMemo(() => parseUrls(text), [text]);
  const single = urls.length === 1 ? urls[0] : null;

  useEffect(() => {
    const t = setTimeout(() => inputRef.current?.focus(), 60);
    return () => clearTimeout(t);
  }, []);

  useEffect(() => {
    setProbe(null);
    setProbeErr(null);
    setName("");
    if (!single) return;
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
  }, [single]);

  const submit = async () => {
    if (!urls.length || busy) return;
    setBusy(true);
    const api = await getApi();
    let ok = 0;
    for (const url of urls) {
      try {
        await api.addDownload({
          url,
          fileName: single && name.trim() && name.trim() !== probe?.fileName ? name.trim() : null,
          saveDir: dir && dir !== settings?.downloadDir ? dir : null,
          headers: null,
          referrer: null,
          startPaused: paused,
          priority,
          connections: conn === "auto" ? null : Number(conn),
        });
        ok++;
      } catch (e) {
        toast({ kind: "error", title: "Couldn't add download", body: `${hostOf(url)}: ${e instanceof Error ? e.message : e}` });
      }
    }
    setBusy(false);
    if (ok > 1) toast({ kind: "info", title: `Added ${ok} downloads` }, 2400);
    if (ok) onDone();
  };

  const browse = async () => {
    const picked = await (await getApi()).pickFolder(dir);
    if (picked) setDir(picked);
  };

  return (
    <form
      className="add"
      onSubmit={(e) => {
        e.preventDefault();
        submit();
      }}
    >
      <div className="sheet__header">
        <div className="sheet__title">Add download</div>
        <button type="button" className="icon-btn" onClick={onDone} aria-label="Close">
          <Icon.X size={15} />
        </button>
      </div>

      <label className="field">
        <span className="field__label">Links</span>
        <textarea
          ref={inputRef}
          className="input input--area"
          value={text}
          placeholder="Paste one or more links — https://…"
          spellCheck={false}
          rows={urls.length > 1 ? 4 : 2}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              submit();
            }
          }}
        />
      </label>

      <AnimatePresence mode="popLayout" initial={false}>
        {single && (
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
                  <div className="probe-card__meta">You can still add it; the engine will retry.</div>
                </>
              ) : (
                <>
                  <input className="input input--bare" value={name} onChange={(e) => setName(e.target.value)} spellCheck={false} aria-label="File name" />
                  <div className="probe-card__meta">
                    <span className="num">{formatBytes(probe?.totalBytes ?? null)}</span>
                    <span className="dot" />
                    <span>{hostOf(probe?.finalUrl ?? single)}</span>
                    {probe && (
                      <span className={`tag${probe.resumable ? "" : " tag--muted"}`}>{probe.resumable ? "Resumable" : "No resume"}</span>
                    )}
                  </div>
                </>
              )}
            </div>
          </motion.div>
        )}
        {urls.length > 1 && (
          <motion.div key="multi" className="probe-card probe-card--multi" layout initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={spring.smooth}>
            <span className="num">{urls.length}</span> links ready · names are detected automatically
          </motion.div>
        )}
      </AnimatePresence>

      <div className="field">
        <span className="field__label">Save to</span>
        <div className="path-row">
          <div className="input input--path" title={dir}>
            <Icon.Folder size={14} />
            <span className="truncate">{dir || "Default folder"}</span>
          </div>
          <Pressable className="btn btn--ghost" onClick={browse}>
            Browse
          </Pressable>
        </div>
      </div>

      <div className="add__grid">
        <div className="field">
          <span className="field__label">Priority</span>
          <Segmented
            label="Priority"
            value={priority}
            onChange={setPriority}
            options={[
              { value: "low", label: "Low" },
              { value: "normal", label: "Normal" },
              { value: "high", label: "High" },
            ]}
          />
        </div>
        <div className="field">
          <span className="field__label">Connections</span>
          <Segmented
            label="Connections"
            value={conn}
            onChange={setConn}
            options={[
              { value: "auto", label: "Auto", title: "Adaptive: ramps up while it helps" },
              { value: "4", label: "4" },
              { value: "8", label: "8" },
              { value: "16", label: "16" },
            ]}
          />
        </div>
      </div>

      <div className="sheet__footer">
        <label className="inline-switch">
          <Switch on={paused} onChange={setPaused} label="Start paused" size="sm" />
          <span>Start paused</span>
        </label>
        <div className="sheet__actions">
          <Pressable className="btn btn--ghost" onClick={onDone}>
            Cancel
          </Pressable>
          <Pressable className="btn btn--primary" type="submit" disabled={!urls.length || busy}>
            <Icon.Down size={15} />
            {urls.length > 1 ? `Download ${urls.length}` : "Download"}
          </Pressable>
        </div>
      </div>
    </form>
  );
}
