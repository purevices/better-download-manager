import { tr } from "../lib/appearance";
import { useStore, setState } from "../lib/store";
import { actions } from "../lib/actions";
import { askDelete } from "./ConfirmDialog";
import { Icon } from "./Icons";
import { MenuItem, MenuLabel, MenuSeparator, Popover, type Anchor } from "./Popover";
import type { Priority } from "../lib/types";

export function RowMenu({ target, onClose }: { target: { id: string; anchor: Anchor } | null; onClose: () => void }) {
  const d = useStore((s) => (target ? s.downloads[target.id] : undefined));
  const close = (fn: () => void) => () => {
    onClose();
    fn();
  };
  const running = d && (d.status === "downloading" || d.status === "queued" || d.status === "probing");
  const done = d?.status === "completed";

  return (
    <Popover open={!!target && !!d} anchor={target?.anchor ?? null} onClose={onClose} minWidth={220}>
      {d && (
        <>
          {done ? (
            <MenuItem icon={<Icon.Open size={15} />} label={tr("Open")} hint="Enter" onSelect={close(() => actions.open(d.id))} />
          ) : running ? (
            <MenuItem icon={<Icon.Pause size={13} />} label={tr("Pause")} hint={tr("Space")} onSelect={close(() => actions.pause(d.id))} />
          ) : d.status === "needs_refresh" ? (
            <MenuItem icon={<Icon.Link size={15} />} label={tr("Refresh link…")} onSelect={close(() => setState({ refreshId: d.id }))} />
          ) : (
            <MenuItem
              icon={d.status === "error" ? <Icon.Retry size={15} /> : <Icon.Play size={13} />}
              label={d.status === "error" ? tr("Retry") : tr("Resume")}
              hint={tr("Space")}
              onSelect={close(() => actions.resume(d.id))}
            />
          )}
          <MenuItem icon={<Icon.Folder size={15} />} label={tr("Show in folder")} onSelect={close(() => actions.showInFolder(d.id))} />
          <MenuItem icon={<Icon.Copy size={15} />} label={tr("Copy link")} onSelect={close(() => actions.copyLink(d.id))} />
          {!done && (
            <>
              <MenuSeparator />
              <MenuLabel>{tr("Priority")}</MenuLabel>
              {(["high", "normal", "low"] as Priority[]).map((p) => (
                <MenuItem
                  key={p}
                  label={tr(p[0].toUpperCase() + p.slice(1))}
                  checked={d.priority === p}
                  onSelect={close(() => actions.setPriority(d.id, p))}
                />
              ))}
            </>
          )}
          <MenuSeparator />
          <MenuItem icon={<Icon.X size={15} />} label={tr("Remove from list")} onSelect={close(() => actions.remove([d.id], false))} />
          <MenuItem icon={<Icon.Trash size={15} />} label={tr("Delete file")} danger onSelect={close(() => askDelete([d.id]))} />
        </>
      )}
    </Popover>
  );
}
