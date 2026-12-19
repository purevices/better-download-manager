import { useSyncExternalStore } from "react";
import { Sheet } from "./Sheet";
import { Pressable } from "./Controls";
import { actions } from "../lib/actions";
import { getState } from "../lib/store";

let pending: string[] | null = null;
const subs = new Set<() => void>();
const set = (v: string[] | null) => {
  pending = v;
  subs.forEach((s) => s());
};

/** Ask before deleting files from disk — the one irreversible action in the app. */
export function askDelete(ids: string[]) {
  if (ids.length) set(ids);
}

export function ConfirmDialog() {
  const ids = useSyncExternalStore(
    (l) => {
      subs.add(l);
      return () => subs.delete(l);
    },
    () => pending,
  );
  const close = () => set(null);
  const names = (ids ?? []).map((id) => getState().downloads[id]?.fileName).filter(Boolean);

  return (
    <Sheet open={!!ids} onClose={close} width={400} label="Delete files">
      <div className="confirm">
        <div className="confirm__title">{names.length > 1 ? `Delete ${names.length} files?` : "Delete file?"}</div>
        <div className="confirm__body">
          {names.length === 1 ? <strong>{names[0]}</strong> : "The selected files"} will be removed from disk. This can't be undone.
        </div>
        <div className="sheet__actions">
          <Pressable className="btn btn--ghost" onClick={close}>
            Cancel
          </Pressable>
          <Pressable
            className="btn btn--danger"
            onClick={() => {
              const target = ids ?? [];
              close();
              actions.remove(target, true);
            }}
          >
            Delete
          </Pressable>
        </div>
      </div>
    </Sheet>
  );
}
