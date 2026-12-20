import { tr } from "../lib/appearance";
import { isTauri } from "../lib/api";
import { useRef, useState } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Icon } from "./Icons";
import { Pressable } from "./Controls";
import { MenuItem, MenuLabel, MenuSeparator, Popover, type Anchor } from "./Popover";
import { getState, matchesFilter, setState, useStore, type FilterKey, type SortKey } from "../lib/store";
import { actions } from "../lib/actions";
import { askDelete } from "./ConfirmDialog";
import { spring } from "../lib/motion";

const SORTS: { key: SortKey; label: string }[] = [
  { key: "newest", label: "Newest" },
  { key: "oldest", label: "Oldest" },
  { key: "name", label: "Name" },
  { key: "name_desc", label: "Name Z–A" },
  { key: "size_asc", label: "Smallest" },
  { key: "progress_asc", label: "Least progress" },
  { key: "size", label: "Size" },
  { key: "progress", label: "Progress" },
];

const FILTERS: { key: FilterKey; label: string; group?: string }[] = [
  { key: "all", label: "All files" },
  { key: "active", label: "In progress" },
  { key: "completed", label: "Completed" },
  { key: "attention", label: "Needs attention" },
  { key: "video", label: "Video", group: "Type" },
  { key: "audio", label: "Audio", group: "Type" },
  { key: "archive", label: "Archives", group: "Type" },
  { key: "program", label: "Programs", group: "Type" },
  { key: "document", label: "Documents", group: "Type" },
  { key: "image", label: "Images", group: "Type" },
];

type MenuKind = "sort" | "filter" | "main";

export function Toolbar() {
  const checkedCount = useStore((s) => Object.keys(s.checked).length);
  const sort = useStore((s) => s.sort);
  const filter = useStore((s) => s.filter);
  const addOpen = useStore((s) => s.addOpen);
  const [menu, setMenu] = useState<null | { kind: MenuKind; anchor: Anchor }>(null);
  const close = () => setMenu(null);
  const menuButton = (kind: MenuKind) => ({
    "aria-haspopup": "menu" as const,
    "aria-expanded": menu?.kind === kind,
    onClick: (e: React.MouseEvent<HTMLButtonElement>) => {
      if (menu?.kind === kind) return close();
      const trigger = e.currentTarget;
      const r = trigger.getBoundingClientRect();
      setMenu({ kind, anchor: { trigger, x: r.left, y: r.bottom + 6, w: r.width, align: kind === "main" ? "end" : "start" } });
    },
  });

  return (
    <div className="toolbar">
      <div className="toolbar__left">
        <AnimatePresence mode="popLayout" initial={false}>
          {checkedCount > 0 ? (
            <motion.div
              key="sel"
              className="selection"
              initial={{ opacity: 0, scale: 0.96, x: -6 }}
              animate={{ opacity: 1, scale: 1, x: 0 }}
              exit={{ opacity: 0, scale: 0.96, transition: { duration: 0.12 } }}
              transition={spring.snappy}
            >
              <span className="selection__count num">{checkedCount} {tr("selected")}</span>
              <span className="selection__div" />
              <SelBtn label={tr("Resume")} onClick={() => actions.resumeMany(Object.keys(getState().checked))}>
                <Icon.Play size={12} />
              </SelBtn>
              <SelBtn label={tr("Pause")} onClick={() => actions.pauseMany(Object.keys(getState().checked))}>
                <Icon.Pause size={12} />
              </SelBtn>
              <SelBtn label={tr("Remove from list")} onClick={() => actions.remove(Object.keys(getState().checked), false)}>
                <Icon.X size={14} />
              </SelBtn>
              <SelBtn label={tr("Delete files")} onClick={() => askDelete(Object.keys(getState().checked))}>
                <Icon.Trash size={14} />
              </SelBtn>
              <span className="selection__div" />
              <button type="button" className="selection__clear" onClick={() => setState({ checked: {} })}>
                {tr("Done")}
              </button>
            </motion.div>
          ) : (
            <motion.div
              key="pills"
              className="toolbar__pills"
              initial={{ opacity: 0, x: -6 }}
              animate={{ opacity: 1, x: 0 }}
              exit={{ opacity: 0, transition: { duration: 0.1 } }}
              transition={spring.snappy}
            >
              <Pressable className="pill" {...menuButton("sort")}>
                <Icon.Sort size={14} />
                {tr(SORTS.find((s) => s.key === sort)?.label ?? "")}
                <Icon.ChevronDown size={13} className="pill__chev" />
              </Pressable>
              <Pressable
                className={`pill${filter !== "all" ? " pill--on" : ""}`}
                {...menuButton("filter")}
              >
                <Icon.Filter size={14} />
                {tr(FILTERS.find((f) => f.key === filter)?.label ?? "")}
                <Icon.ChevronDown size={13} className="pill__chev" />
              </Pressable>
            </motion.div>
          )}
        </AnimatePresence>
      </div>

      <div className="toolbar__right">
        <div className="add-slot">
          {!addOpen ? (
            <motion.button
              type="button"
              layoutId="add-download"
              className="btn btn--primary add-btn"
              style={{ borderRadius: 999 }}
              onClick={() => actions.openAdd()}
              whileTap={{ scale: 0.97 }}
              transition={spring.sheet}
              title={tr("Add download (Ctrl+N)")}
            >
              <motion.span className="add-btn__inner" initial={{ opacity: 0 }} animate={{ opacity: 1, transition: { delay: 0.12 } }}>
                <Icon.Plus size={15} strokeWidth={2.2} /> {tr("Add download")}
              </motion.span>
            </motion.button>
          ) : (
            <div className="add-btn add-btn--ghost" />
          )}
        </div>
        <SearchField />
        <Pressable
          className="icon-btn icon-btn--lg"
          aria-label={tr("Menu")}
          {...menuButton("main")}
        >
          <Icon.Menu size={18} />
        </Pressable>
      </div>

      <Popover open={menu?.kind === "sort"} anchor={menu?.anchor ?? null} onClose={close} minWidth={180}>
        <MenuLabel>{tr("Sort by")}</MenuLabel>
        {SORTS.map((s) => (
          <MenuItem
            key={s.key}
            label={tr(s.label)}
            checked={sort === s.key}
            onSelect={() => {
              setState({ sort: s.key });
              close();
            }}
          />
        ))}
      </Popover>

      <Popover open={menu?.kind === "filter"} anchor={menu?.anchor ?? null} onClose={close} minWidth={210}>
        <FilterMenu onPick={close} />
      </Popover>

      <Popover open={menu?.kind === "main"} anchor={menu?.anchor ?? null} onClose={close} minWidth={230}>
        <MenuItem icon={<Icon.Plus size={15} />} label={tr("Add download")} hint="Ctrl+N" onSelect={() => (close(), actions.openAdd())} />
        <MenuSeparator />
        <MenuItem icon={<Icon.Play size={13} />} label={tr("Resume all")} onSelect={() => (close(), actions.resumeAll())} />
        <MenuItem icon={<Icon.Pause size={13} />} label={tr("Pause all")} onSelect={() => (close(), actions.pauseAll())} />
        <MenuSeparator />
        <MenuItem
          icon={<Icon.Panel size={15} />}
          label={tr("Details panel")}
          hint="Ctrl+D"
          checked={getState().detailOpen}
          onSelect={() => (close(), setState((s) => ({ detailOpen: !s.detailOpen })))}
        />
        <MenuItem icon={<Icon.Globe size={15} />} label={tr("Browser extension")} onSelect={() => (close(), setState({ extensionOpen: true }))} />
        <MenuItem icon={<Icon.Settings size={15} />} label={tr("Settings")} hint="Ctrl+," onSelect={() => (close(), setState({ settingsOpen: true }))} />
        {isTauri && <MenuItem icon={<Icon.X size={15} />} label={tr("Quit")} onSelect={async () => {
          close();
          const { invoke } = await import("@tauri-apps/api/core");
          await invoke("quit_app");
        }} />}
      </Popover>
    </div>
  );
}

function SelBtn({ label, onClick, children }: { label: string; onClick: () => void; children: React.ReactNode }) {
  return (
    <Pressable className="icon-btn" aria-label={label} title={label} onClick={onClick}>
      {children}
    </Pressable>
  );
}

function FilterMenu({ onPick }: { onPick: () => void }) {
  const filter = useStore((s) => s.filter);
  const downloads = useStore((s) => s.downloads);
  const all = Object.values(downloads);
  let lastGroup: string | undefined;
  return (
    <>
      {FILTERS.map((f) => {
        const count = all.filter((d) => matchesFilter(d, f.key)).length;
        if (f.group && count === 0) return null;
        const header = f.group && f.group !== lastGroup ? ((lastGroup = f.group), true) : false;
        return (
          <div key={f.key}>
            {header && (
              <>
                <MenuSeparator />
                <MenuLabel>{tr(f.group ?? "")}</MenuLabel>
              </>
            )}
            <MenuItem
              label={tr(f.label)}
              checked={filter === f.key}
              hint={String(count)}
              onSelect={() => {
                setState({ filter: f.key });
                onPick();
              }}
            />
          </div>
        );
      })}
    </>
  );
}

function SearchField() {
  const search = useStore((s) => s.search);
  const [focused, setFocused] = useState(false);
  const ref = useRef<HTMLInputElement>(null);
  return (
    <motion.label
      className={`search${focused ? " search--focus" : ""}`}
      animate={{ width: focused || search ? 300 : 236 }}
      transition={spring.snappy}
    >
      <Icon.Search size={15} />
      <input
        ref={ref}
        id="search-input"
        value={search}
        aria-label={tr("Search downloads")}
        placeholder={tr("Search downloads")}
        spellCheck={false}
        onFocus={() => setFocused(true)}
        onBlur={() => setFocused(false)}
        onChange={(e) => setState({ search: e.target.value })}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            setState({ search: "" });
            ref.current?.blur();
          }
        }}
      />
      <AnimatePresence>
        {search ? (
          <motion.button
            type="button"
            className="search__clear"
            aria-label={tr("Clear search")}
            initial={{ opacity: 0, scale: 0.6 }}
            animate={{ opacity: 1, scale: 1 }}
            exit={{ opacity: 0, scale: 0.6 }}
            transition={spring.micro}
            onClick={() => setState({ search: "" })}
          >
            <Icon.X size={12} />
          </motion.button>
        ) : (
          !focused && (
            <motion.kbd className="kbd" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>
              Ctrl F
            </motion.kbd>
          )
        )}
      </AnimatePresence>
    </motion.label>
  );
}
