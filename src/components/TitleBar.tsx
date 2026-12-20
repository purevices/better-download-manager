import { tr } from "../lib/appearance";
import { isTauri } from "../lib/api";
import { useStore } from "../lib/store";
import { Icon } from "./Icons";
import { formatSpeed } from "../lib/format";

async function win() {
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  return getCurrentWindow();
}

/** Custom frameless title bar: drag region, live summary, Windows-style caption buttons. */
export function TitleBar() {
  const active = useStore((s) => Object.values(s.downloads).filter((d) => d.status === "downloading").length);
  const down = useStore((s) => s.globalDownBps);

  return (
    // data-tauri-drag-region handles dragging and double-click-to-maximize natively.
    <div className="titlebar" data-tauri-drag-region>
      <div className="titlebar__brand" data-tauri-drag-region>
        <span className="titlebar__mark">
          <Icon.Logo size={15} />
        </span>
        <span data-tauri-drag-region>Better Download Manager</span>
      </div>
      <div className="titlebar__summary" data-tauri-drag-region>
        {active > 0 && (
          <span data-tauri-drag-region>
            {active} {tr("active ·")} <span className="num">{formatSpeed(down)}</span>
          </span>
        )}
      </div>
      {isTauri && (
        <div className="titlebar__controls">
          <button type="button" className="caption-btn" aria-label={tr("Minimize")} onClick={async () => (await win()).minimize()}>
            <Icon.Minimize size={16} />
          </button>
          <button type="button" className="caption-btn" aria-label={tr("Maximize")} onClick={async () => (await win()).toggleMaximize()}>
            <Icon.Maximize size={14} />
          </button>
          <button type="button" className="caption-btn caption-btn--close" aria-label={tr("Close")} onClick={async () => (await win()).close()}>
            <Icon.Close size={16} />
          </button>
        </div>
      )}
    </div>
  );
}
