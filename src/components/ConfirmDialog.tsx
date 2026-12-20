import { tr } from "../lib/appearance";
import { Sheet } from "./Sheet";
import { Pressable } from "./Controls";
import { actions } from "../lib/actions";
import { getState, setState, useStore } from "../lib/store";

/** Ask before deleting files from disk. */
export function askDelete(ids: string[]) {
  if (ids.length) setState({ deletingIds: ids });
}

export function ConfirmDialog() {
  const ids = useStore((s) => s.deletingIds);
  const close = () => setState({ deletingIds: null });
  const names = (ids ?? []).map((id) => getState().downloads[id]?.fileName).filter(Boolean);

  return (
    <Sheet open={!!ids} onClose={close} width={400} label={tr("Delete files")}>
      <div className="confirm">
        <div className="confirm__title">{names.length > 1 ? tr("Delete {count} files?", { count: names.length }) : tr("Delete file?")}</div>
        <div className="confirm__body">
          {names.length === 1 ? <strong>{names[0]}</strong> : tr("The selected files")}<br />{tr("This permanently deletes the selection from disk.")}
        </div>
        <div className="sheet__actions">
          <Pressable className="btn btn--ghost" onClick={close}>
            {tr("Cancel")}
          </Pressable>
          <Pressable
            className="btn btn--danger"
            onClick={() => {
              const target = ids ?? [];
              close();
              actions.remove(target, true);
            }}
          >
            {tr("Delete")}
          </Pressable>
        </div>
      </div>
    </Sheet>
  );
}
