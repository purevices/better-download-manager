import { memo, useMemo, useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { tr, useLanguage } from "../lib/appearance";
import { useVirtualizer } from "@tanstack/react-virtual";
import { getState, setState, useStore, visibleIds, type SortKey } from "../lib/store";
import { actions } from "../lib/actions";
import { formatAdded, formatBytes, formatEta, hostOf, checksumWarning, downloadPercent } from "../lib/format";
import { spring, fade } from "../lib/motion";
import type { Download } from "../lib/types";
import { FileGlyph, Icon } from "./Icons";
import { ProgressBar, type BarState } from "./ProgressBar";
import { Bytes, Percent } from "./Numbers";
import { Checkbox } from "./Controls";
import { RowMenu } from "./RowMenu";
import type { Anchor } from "./Popover";

const APP_START = Date.now();

export function useVisibleIds() {
  const version = useStore((s) => s.structureVersion);
  const sort = useStore((s) => s.sort);
  const filter = useStore((s) => s.filter);
  const search = useStore((s) => s.search);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  return useMemo(() => visibleIds(getState()), [version, sort, filter, search]);
}

export function DownloadTable() {
  const ids = useVisibleIds();
  const ready = useStore((s) => s.ready);
  const focusedId = useStore((s) => s.focusedId);
  const parentRef = useRef<HTMLDivElement>(null);
  const [menu, setMenu] = useState<{ id: string; anchor: Anchor } | null>(null);

  const virtualizer = useVirtualizer({
    count: ids.length,
    getScrollElement: () => parentRef.current,
    estimateSize: () => 46,
    overscan: 8,
    getItemKey: (i) => ids[i],
  });

  const items = virtualizer.getVirtualItems();
  const focused = items.find((v) => ids[v.index] === focusedId);
  return (
    <div className="table"
      role="grid"
      aria-rowcount={ids.length + 1}
      aria-colcount={7}
      aria-label={tr("Downloads")}
      aria-multiselectable="true"
      aria-activedescendant={focused ? "download-" + focusedId : undefined}
      tabIndex={0}
      onKeyDown={(e) => onTableKey(e, ids, (index) => virtualizer.scrollToIndex(index, { align: "auto" }))}
    >
      <TableHeader ids={ids} />
      <div
        className="table__body"
        ref={parentRef}
        role={ids.length ? "rowgroup" : undefined}
      >
        {ready && ids.length === 0 ? (
          <EmptyState />
        ) : (
          <div style={{ height: virtualizer.getTotalSize(), position: "relative" }}>
            {items.map((v) => (
              <Row
                key={v.key as string}
                rowIndex={v.index + 2}
                id={ids[v.index]}
                y={v.start}
                onMenu={(anchor) => setMenu({ id: ids[v.index], anchor })}
              />
            ))}
          </div>
        )}
      </div>
      <RowMenu target={menu} onClose={() => setMenu(null)} />
    </div>
  );
}

function onTableKey(e: React.KeyboardEvent, ids: string[], scroll: (index: number) => void) {
  if (e.target !== e.currentTarget || !ids.length) return;
  const s = getState();
  const i = s.focusedId ? ids.indexOf(s.focusedId) : -1;
  if (["ArrowDown", "ArrowUp", "Home", "End"].includes(e.key)) {
    e.preventDefault();
    const index = e.key === "Home" ? 0 : e.key === "End" ? ids.length - 1 :
      Math.max(0, Math.min(ids.length - 1, i + (e.key === "ArrowDown" ? 1 : -1)));
    setState({ focusedId: ids[index] });
    scroll(index);
  } else if (e.key === " " && i >= 0 && s.focusedId) {
    e.preventDefault();
    const d = s.downloads[s.focusedId];
    if (d) actions.toggle(d);
  } else if (e.key === "Enter" && i >= 0 && s.focusedId) {
    const d = s.downloads[s.focusedId];
    if (d?.status === "completed") actions.open(d.id);
  } else if ((e.key === "a" || e.key === "A") && (e.ctrlKey || e.metaKey)) {
    e.preventDefault();
    const checked: Record<string, true> = {};
    ids.forEach((id) => (checked[id] = true));
    setState({ checked });
  }
}

const SORTABLE: Partial<Record<string, [SortKey, SortKey]>> = {
  name: ["name", "name_desc"],
  size: ["size", "size_asc"],
  status: ["progress", "progress_asc"],
  added: ["newest", "oldest"],
};

function TableHeader({ ids }: { ids: string[] }) {
  const checkedCount = useStore((s) => ids.reduce((total, id) => total + Number(!!s.checked[id]), 0));
  const sort = useStore((s) => s.sort);
  const all = ids.length > 0 && checkedCount >= ids.length;
  const some = checkedCount > 0 && !all;

  const toggleAll = () => {
    if (all) setState({ checked: {} });
    else {
      const checked: Record<string, true> = {};
      ids.forEach((id) => (checked[id] = true));
      setState({ checked });
    }
  };

  const head = (key: string, label: string, cls: string) => {
    const s = SORTABLE[key];
    const activeSort = s && (sort === s[0] || sort === s[1]);
    const ascending = ["oldest", "name", "size_asc", "progress_asc"].includes(sort);
    return (
      <div role="columnheader" aria-sort={activeSort ? ascending ? "ascending" : "descending" : undefined}>
      <button
        type="button"
        className={`th ${cls}${activeSort ? " th--active" : ""}`}
        onClick={() => s && setState({ sort: sort === s[0] ? s[1] : s[0] })}
        disabled={!s}
      >
        {label}
        {activeSort && (
          <motion.span className="th__arrow" animate={{ rotate: ascending ? 180 : 0 }} transition={spring.micro}>
            <Icon.ChevronDown size={12} />
          </motion.span>
        )}
      </button>
      </div>
    );
  };

  return (
    <div className="table__head" role="row" aria-rowindex={1}>
      <div className="c-check" role="columnheader">
        <Checkbox checked={all} indeterminate={some} onChange={toggleAll} label={tr("Select all")} />
      </div>
      <div className="c-toggle" role="columnheader" aria-label={tr("Actions")} />
      {head("name", tr("Name"), "c-name")}
      {head("size", tr("Size"), "c-size")}
      {head("status", tr("Status"), "c-status")}
      <div className="th c-speed" role="columnheader">{tr("Speed")}</div>
      {head("added", tr("Time"), "c-added")}
    </div>
  );
}

function barState(d: Download): BarState {
  switch (d.status) {
    case "downloading":
    case "probing":
    case "verifying":
      return "active";
    case "paused":
      return "paused";
    case "queued":
      return "queued";
    case "completed":
      return "done";
    default:
      return "error";
  }
}

const Row = memo(function Row({ id, rowIndex, y, onMenu }: { id: string; rowIndex: number; y: number; onMenu: (a: Anchor) => void }) {
  useLanguage();
  const d = useStore((s) => s.downloads[id]);
  const focused = useStore((s) => s.focusedId === id);
  const checked = useStore((s) => !!s.checked[id]);
  if (!d) return null;

  const fresh = d.addedAt > APP_START && Date.now() - d.addedAt < 1500;
  const active = d.status === "downloading" || d.status === "probing" || d.status === "verifying";
  const done = d.status === "completed";

  return (
    <motion.div
      className={`row${focused ? " row--focused" : ""}${checked ? " row--checked" : ""}${done ? " row--done" : ""}`}
      role="row"
      id={"download-" + id}
      aria-rowindex={rowIndex}
      aria-selected={checked}
      initial={fresh ? { y: y - 10, opacity: 0 } : { y, opacity: 1 }}
      animate={{ y, opacity: 1 }}
      transition={spring.smooth}
      onMouseDown={(e) => {
        if (e.button === 0) {
          e.currentTarget.closest<HTMLElement>('[role="grid"]')?.focus({ preventScroll: true });
          setState({ focusedId: id });
        }
      }}
      onDoubleClick={(e) => {
        if (done && !(e.target as HTMLElement).closest("button")) actions.open(id);
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        setState({ focusedId: id });
        onMenu({ x: e.clientX, y: e.clientY });
      }}
    >
      <div role="gridcell" className="c-check" onMouseDown={(e) => e.stopPropagation()}>
        <Checkbox
          checked={checked}
          onChange={() =>
            setState((s) => {
              const next = { ...s.checked };
              if (next[id]) delete next[id];
              else next[id] = true;
              return { checked: next };
            })
          }
          label={tr("Select {name}", { name: d.fileName })}
        />
      </div>
      <div role="gridcell" className="c-toggle">
        <motion.button
          type="button"
          className="icon-btn icon-btn--row"
          whileTap={{ scale: 0.88 }}
          transition={spring.micro}
          onMouseDown={(e) => e.stopPropagation()}
          onClick={() => actions.toggle(d)}
          aria-label={active || d.status === "queued" ? tr("Pause") : done ? tr("Open") : tr("Resume")}
        >
          <AnimatePresence mode="popLayout" initial={false}>
            <motion.span
              key={active || d.status === "queued" ? "pause" : done ? "done" : "play"}
              initial={{ opacity: 0, scale: 0.6 }}
              animate={{ opacity: 1, scale: 1 }}
              exit={{ opacity: 0, scale: 0.6 }}
              transition={spring.micro}
              className="icon-swap"
            >
              {active || d.status === "queued" ? (
                <Icon.Pause size={13} />
              ) : done ? (
                <Icon.Folder size={15} />
              ) : (
                <Icon.Play size={13} />
              )}
            </motion.span>
          </AnimatePresence>
        </motion.button>
      </div>
      <div role="gridcell" className="c-name">
        <span className="file-glyph">
          <FileGlyph category={d.category} />
        </span>
        <span className="name-stack">
          <span className="name" title={d.fileName}>
            {d.fileName}
          </span>
          <span className="host">{hostOf(d.finalUrl ?? d.url) || "—"}</span>
        </span>
      </div>
      <div role="gridcell" className="c-size num">{formatBytes(d.totalBytes)}</div>
      <div role="gridcell" className="c-status">
        <StatusCell d={d} />
      </div>
      <div role="gridcell" className="c-speed">
        {active && d.speedBps > 0 ? <Bytes bytes={d.speedBps} perSecond /> : <span className="muted">—</span>}
      </div>
      <div role="gridcell" className="c-added">
        {active && d.etaSecs != null ? (
          <span className="num eta">{formatEta(d.etaSecs)}</span>
        ) : (
          <span className="muted">{formatAdded(d.addedAt)}</span>
        )}
      </div>
    </motion.div>
  );
});

function StatusCell({ d }: { d: Download }) {
  const pct = downloadPercent(d);
  const mismatch = checksumWarning(d);
  const kind =
    d.status === "completed" ? mismatch ? "mismatch" : "done" : d.status === "error" ? "error" : d.status === "needs_refresh" ? "refresh" : "bar";

  return (
    <AnimatePresence mode="wait" initial={false}>
      {kind === "bar" && (
        <motion.div key="bar" className="status-bar" exit={{ opacity: 0, scaleX: 0.2, transition: { duration: 0.18 } }} style={{ originX: 0 }}>
          <ProgressBar value={pct == null ? null : pct / 100} state={barState(d)} />
          <span className="status-bar__pct">
            {d.status === "queued" ? (
              <span className="muted" title={d.retryAt ? new Date(d.retryAt).toLocaleString() : undefined}>{d.retryAt ? tr("Retry") : tr("Queued")}</span>
            ) : d.status === "verifying" ? (
              <span className="muted">{d.kind === "media" ? tr("Merging") : tr("Checking")}</span>
            ) : d.status === "paused" ? (
              <span className="muted">{pct == null ? tr("Paused") : `${Math.floor(pct)}%`}</span>
            ) : pct == null ? (
              <span className="muted">{d.status === "probing" ? tr("Starting") : "—"}</span>
            ) : (
              <Percent value={pct} />
            )}
          </span>
        </motion.div>
      )}
      {kind === "mismatch" && <motion.div key="mismatch" className="status-label status-label--error">
        <Icon.Alert size={14} /> {tr("Hash mismatch")}
      </motion.div>}
      {kind === "done" && (
        <motion.div key="done" className="status-label" initial={{ opacity: 0, x: -6 }} animate={{ opacity: 1, x: 0 }} transition={spring.smooth}>
          <motion.svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.2} strokeLinecap="round" strokeLinejoin="round">
            <motion.path d="m5 12.5 4.5 4.5L19 7.5" initial={{ pathLength: 0 }} animate={{ pathLength: 1 }} transition={{ duration: 0.35, ease: [0.2, 0, 0, 1], delay: 0.05 }} />
          </motion.svg>
          {d.seeding ? tr("Seeding") : d.checksum || d.kind === "torrent" ? tr("Verified") : tr("Completed")}
        </motion.div>
      )}
      {kind === "error" && (
        <motion.div key="error" className="status-label status-label--error" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={fade} title={d.error ?? undefined}>
          <Icon.Alert size={14} />
          <span className="truncate">{d.error ?? tr("Failed")}</span>
        </motion.div>
      )}
      {kind === "refresh" && (
        <motion.div key="refresh" className="status-label status-label--refresh" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={fade}>
          <Icon.Link size={14} />
          <span className="truncate">{tr("Link expired")}</span>
          <button
            type="button"
            className="chip-btn"
            onMouseDown={(e) => e.stopPropagation()}
            onClick={() => setState({ refreshId: d.id })}
          >
            {tr("Refresh")}
          </button>
        </motion.div>
      )}
    </AnimatePresence>
  );
}

function EmptyState() {
  const filtered = useStore((s) => s.filter !== "all" || s.search.trim() !== "");
  return (
    <motion.div className="empty" initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} transition={spring.smooth}>
      <div className="empty__mark">
        <Icon.Logo size={28} />
      </div>
      {filtered ? (
        <>
          <div className="empty__title">{tr("Nothing matches")}</div>
          <div className="empty__body">{tr("Try a different filter or search.")}</div>
          <button type="button" className="btn btn--ghost" onClick={() => setState({ filter: "all", search: "" })}>
            {tr("Clear filters")}
          </button>
        </>
      ) : (
        <>
          <div className="empty__title">{tr("No downloads yet")}</div>
          <div className="empty__body">{tr("Paste a link, drop one onto this window, or press Ctrl+N.")}</div>
          <button type="button" className="btn btn--primary" onClick={() => actions.openAdd()}>
            <Icon.Plus size={15} /> {tr("Add download")}
          </button>
        </>
      )}
    </motion.div>
  );
}
