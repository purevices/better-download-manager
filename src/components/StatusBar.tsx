import { tr } from "../lib/appearance";
import { useSyncExternalStore } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Icon } from "./Icons";
import { Segmented, Switch } from "./Controls";
import { Bytes } from "./Numbers";
import { setState, useStore } from "../lib/store";
import { actions, dismissToast, toastStore } from "../lib/actions";
import { formatSpeed } from "../lib/format";
import { spring } from "../lib/motion";
import type { SpeedMode } from "../lib/types";

export function StatusBar() {
  const settings = useStore((s) => s.settings);
  const down = useStore((s) => s.globalDownBps);
  const up = useStore((s) => s.globalUpBps);
  const detailOpen = useStore((s) => s.detailOpen);
  const counts = useStore((s) => {
    let active = 0;
    let queued = 0;
    let seeding = 0;
    for (const d of Object.values(s.downloads)) {
      if (d.seeding) seeding++;
      if (d.status === "downloading") active++;
      else if (d.status === "queued") queued++;
    }
    return `${active}|${queued}|${seeding}`;
  });
  const [active, queued, seeding] = counts.split("|").map(Number);

  return (
    <div className="statusbar">
      <div className="statusbar__group">
        <label className="limiter" title={settings?.speedLimitBps ? tr("Limit {speed}", { speed: formatSpeed(settings.speedLimitBps) }) : tr("Speed limiter")}>
          <Switch
            size="sm"
            on={!!settings?.speedLimitEnabled}
            onChange={(v) => actions.updateSettings({ speedLimitEnabled: v })}
            label={tr("Speed limiter")}
          />
          <AnimatePresence mode="popLayout" initial={false}>
            <motion.span
              key={settings?.speedLimitEnabled ? "on" : "off"}
              className="limiter__label"
              initial={{ opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: -4 }}
              transition={spring.micro}
            >
              {settings?.speedLimitEnabled && settings.speedLimitBps ? `≤ ${formatSpeed(settings.speedLimitBps)}` : tr("No limit")}
            </motion.span>
          </AnimatePresence>
        </label>
        <span className="statusbar__div" />
        <span className="rate" title={tr("Total download speed")}>
          <Icon.Down size={13} />
          <Bytes bytes={down} perSecond />
        </span>
        <span className="rate rate--muted" title={tr("Total upload speed")}>
          <Icon.Up size={13} />
          <Bytes bytes={up} perSecond />
        </span>
        <span className="statusbar__div" />
        <Segmented<SpeedMode>
          size="sm"
          label={tr("Speed mode")}
          value={settings?.speedMode ?? "high"}
          onChange={(m) => actions.updateSettings({ speedMode: m })}
          options={[
            { value: "low", label: tr("Low"), title: tr("Low leaves most bandwidth for other apps") },
            { value: "medium", label: tr("Medium"), title: tr("Medium balances downloads with other traffic") },
            { value: "high", label: tr("High"), title: tr("High uses the full available speed") },
          ]}
        />
      </div>
      <div className="statusbar__group statusbar__group--right">
        <span className="muted num">
          {active > 0 ? tr("{count} downloading", { count: active }) : seeding ? tr("{count} seeding", { count: seeding }) : tr("Idle")}
          {queued > 0 ? " " + tr("· {count} queued", { count: queued }) : ""}
        </span>
        {!detailOpen && (
          <button type="button" className="icon-btn" title={tr("Show details (Ctrl+D)")} aria-label={tr("Show details")} onClick={() => setState({ detailOpen: true })}>
            <Icon.Panel size={15} />
          </button>
        )}
      </div>
    </div>
  );
}

export function Toasts() {
  const toasts = useSyncExternalStore(toastStore.subscribe, toastStore.get);
  return (
    <div className="toasts" aria-live="polite">
      <AnimatePresence initial={false}>
        {toasts.map((t) => (
          <motion.div
            key={t.id}
            layout
            className={`glass toast toast--${t.kind}`}
            initial={{ opacity: 0, y: 16, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, scale: 0.96, transition: { duration: 0.14 } }}
            transition={spring.smooth}
            onClick={() => dismissToast(t.id)}
          >
            <span className="toast__icon">
              {t.kind === "error" ? <Icon.Alert size={15} /> : t.kind === "done" ? <Icon.Check size={15} /> : <Icon.Logo size={14} />}
            </span>
            <div className="toast__text">
              <div className="toast__title">{t.title}</div>
              {t.body && <div className="toast__body">{t.body}</div>}
            </div>
            {t.action && (
              <button
                type="button"
                className="chip-btn"
                onClick={(e) => {
                  e.stopPropagation();
                  t.action?.run();
                  dismissToast(t.id);
                }}
              >
                {t.action.label}
              </button>
            )}
          </motion.div>
        ))}
      </AnimatePresence>
    </div>
  );
}
