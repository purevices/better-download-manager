import { locale, tr } from "../lib/appearance";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Sheet } from "./Sheet";
import { Pressable, Segmented } from "./Controls";
import { Icon } from "./Icons";
import { modalOpen, setState, useStore } from "../lib/store";
import { toast } from "../lib/actions";
import { getApi } from "../lib/api";
import { spring } from "../lib/motion";
import type { ExtensionStatus } from "../lib/types";

const PROMPTED_KEY = "bdm.extensionPrompted";

export async function refreshExtensionStatus(): Promise<ExtensionStatus | null> {
  try {
    const status = await (await getApi()).getExtensionStatus();
    setState({ extensionStatus: status });
    return status;
  } catch {
    return null;
  }
}

/** On first launch, offer the browser setup once if the extension isn't connected yet. */
export async function maybePromptExtensionSetup() {
  try {
    if (localStorage.getItem(PROMPTED_KEY)) return;
  } catch {
    return;
  }
  const status = await refreshExtensionStatus();
  if (!status || status.installed || modalOpen()) return;
  try {
    localStorage.setItem(PROMPTED_KEY, "1");
  } catch {
    /* ignore */
  }
  setState({ extensionOpen: true });
}

async function copy(text: string, what: string) {
  try {
    await navigator.clipboard.writeText(text);
    toast({ title: tr("{item} copied", { item: what }), kind: "info" });
  } catch {
    toast({ title: tr("Couldn’t copy {item}", { item: what }), kind: "error" });
  }
}

export function ExtensionSheet() {
  const open = useStore((s) => s.extensionOpen);
  const status = useStore((s) => s.extensionStatus);
  const [busy, setBusy] = useState(false);
  const [browser, setBrowser] = useState<string | null>(null);
  const close = () => setState({ extensionOpen: false });

  // Poll while open so the last step flips to "Connected" the moment the extension says hello.
  useEffect(() => {
    if (!open) return;
    refreshExtensionStatus();
    const t = setInterval(refreshExtensionStatus, 1500);
    return () => clearInterval(t);
  }, [open]);

  const browsers = useMemo(() => {
    const all = status?.browsers ?? [];
    const found = all.filter((b) => b.detected);
    return found.length ? found : all;
  }, [status]);
  const current = browsers.find((b) => b.key === browser) ?? browsers[0];

  const firefox = current?.key === "firefox";
  const folder = firefox ? status?.firefoxDir : status?.extensionDir;
  const installed = !!status?.installed;
  const connected = !!status?.connected;
  const active = !installed ? 1 : !connected ? 2 : 3;

  const install = async () => {
    setBusy(true);
    try {
      const next = await (await getApi()).setupExtension();
      setState({ extensionStatus: next });
    } catch (e) {
      toast({ title: tr("Setup failed"), body: String(e), kind: "error" });
    } finally {
      setBusy(false);
    }
  };

  const openPage = async () => {
    if (!current) return;
    try {
      await (await getApi()).openBrowserExtensionsPage(current.key);
    } catch {
      copy(current.extensionsUrl, tr("Address"));
    }
  };

  const remove = async () => {
    try {
      const next = await (await getApi()).removeExtensionRegistration();
      setState({ extensionStatus: next });
      toast({ title: tr("Browser connector removed"), body: tr("Remove the extension from your browser too."), kind: "info" });
    } catch (e) {
      toast({ title: tr("Couldn't remove the connector"), body: String(e), kind: "error" });
    }
  };

  return (
    <Sheet open={open} onClose={close} width={540} label={tr("Connect your browser")}>
      <div className="add ext">
        <div className="sheet__header ext__header">
          <div className="ext__hero">
            <div className="ext__tile" aria-hidden="true">
              <Icon.Logo size={26} />
            </div>
            <div>
              <div className="sheet__title">{tr("Connect your browser")}</div>
              <div className="ext__lede">
                {tr("Send downloads from your browser straight here, with the cookies and referrer the site expects.")}
              </div>
            </div>
          </div>
          <button type="button" className="icon-btn" onClick={close} aria-label={tr("Close")}>
            <Icon.X size={15} />
          </button>
        </div>

        <ol className="steps">
          <Step n={1} state={installed ? "done" : "active"} title={tr("Install the connector")} doneTitle={tr("Connector installed")}>
            <p className="hint">
              {tr("Lets")} {browserList(status)} {tr("connect to this app without administrator privileges or opening a network port.")}
            </p>
            <div className="steps__actions">
              <Pressable className="btn btn--primary btn--sm" onClick={install} disabled={busy}>
                {busy ? <span className="spinner" aria-hidden="true" /> : <Icon.Down size={14} />}
                {busy ? tr("Installing") : tr("Install")}
              </Pressable>
            </div>
          </Step>

          <Step
            n={2}
            state={connected ? "done" : active === 2 ? "active" : "todo"}
            title={tr("Add the extension to your browser")}
            doneTitle={tr("Extension added")}
          >
            {browsers.length > 1 && current && (
              <Segmented
                label={tr("Browser")}
                size="sm"
                value={current.key}
                onChange={setBrowser}
                options={browsers.map((b) => ({ value: b.key, label: b.name }))}
              />
            )}
            <ol className="howto">
              <li>
                <span className="howto__n">1</span>
                <span>
                  {tr("Open")} <code className="kbd-code">{current?.extensionsUrl ?? "chrome://extensions"}</code>
                </span>
                <Pressable className="btn btn--ghost btn--sm howto__btn" onClick={openPage}>
                  {tr("Open")} <Icon.ArrowRight size={13} />
                </Pressable>
              </li>
              <li>
                <span className="howto__n">2</span>
                <span>
                  {firefox ? <>{tr("Choose")} <strong>{tr("Load Temporary Add-on")}</strong></> : <>{tr("Turn on")} <strong>{tr("Developer mode")}</strong></>}
                </span>
              </li>
              <li>
                <span className="howto__n">3</span>
                <span>
                  {firefox ? <>{tr("Select")} <strong>manifest.json</strong> {tr("in this folder. Reload it after restarting Firefox.")}</> : <>{tr("Click")} <strong>{tr("Load unpacked")}</strong> {tr("and choose the extension folder")}</>}
                </span>
                <Pressable
                  className="btn btn--ghost btn--sm howto__btn"
                  onClick={() => folder && copy(folder, tr("Folder path"))}
                  title={folder}
                >
                  <Icon.Copy size={13} /> {tr("Copy path")}
                </Pressable>
              </li>
            </ol>
            <button type="button" className="link-btn" onClick={async () => (await getApi()).openExtensionFolder(firefox)}>
              <Icon.Folder size={13} /> {tr("Show the folder")}
            </button>
          </Step>

          <Step n={3} state={connected ? "done" : installed ? "active" : "todo"} title={tr("Waiting for the extension")} doneTitle={tr("Connected")} last>
            {!connected && (
              <div className="waiting">
                <span className="waiting__pulse" aria-hidden="true" />
                {tr("This step finishes on its own once the extension loads.")}
              </div>
            )}
          </Step>
        </ol>

        <AnimatePresence initial={false}>
          {connected && (
            <motion.div
              className="ext__done"
              initial={{ opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0 }}
              transition={spring.smooth}
            >
              {tr("Downloads you start in your browser now open here. Click the toolbar icon in your browser to see progress without leaving the page.")}
            </motion.div>
          )}
        </AnimatePresence>

        <div className="sheet__footer">
          <div>
            {installed && (
              <button type="button" className="link-btn link-btn--muted" onClick={remove}>
                {tr("Remove connector")}
              </button>
            )}
          </div>
          <div className="sheet__actions">
            <Pressable className={connected ? "btn btn--primary" : "btn btn--ghost"} onClick={close}>
              {connected ? tr("Done") : tr("Not now")}
            </Pressable>
          </div>
        </div>
      </div>
    </Sheet>
  );
}

function browserList(status: ExtensionStatus | null): string {
  const names = (status?.browsers ?? []).filter((b) => b.detected).map((b) => b.name);
  if (!names.length) return tr("Chrome, Edge, Firefox, Brave, Vivaldi and Opera");
  if (names.length === 1) return names[0];
  return new Intl.ListFormat(locale()).format(names);
}

type StepState = "todo" | "active" | "done";

function Step({
  n,
  state,
  title,
  doneTitle,
  last,
  children,
}: {
  n: number;
  state: StepState;
  title: string;
  doneTitle: string;
  last?: boolean;
  children?: ReactNode;
}) {
  return (
    <li className={`step step--${state}${last ? " step--last" : ""}`}>
      <div className="step__rail" aria-hidden="true">
        <span className="step__dot">
          <AnimatePresence initial={false} mode="popLayout">
            {state === "done" ? (
              <motion.svg
                key="check"
                width="12"
                height="12"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth={3}
                strokeLinecap="round"
                strokeLinejoin="round"
                initial={{ scale: 0.4, opacity: 0 }}
                animate={{ scale: 1, opacity: 1 }}
                transition={spring.snappy}
              >
                <motion.path d="m5 12.5 4.5 4.5L19 7.5" initial={{ pathLength: 0 }} animate={{ pathLength: 1 }} transition={{ duration: 0.3, delay: 0.05 }} />
              </motion.svg>
            ) : (
              <motion.span key="n" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0, scale: 0.6 }}>
                {n}
              </motion.span>
            )}
          </AnimatePresence>
        </span>
        {!last && <span className="step__line" />}
      </div>
      <div className="step__body">
        <div className="step__title">{state === "done" ? doneTitle : title}</div>
        <AnimatePresence initial={false}>
          {state === "active" && children && (
            <motion.div
              className="step__content"
              initial={{ height: 0, opacity: 0 }}
              animate={{ height: "auto", opacity: 1 }}
              exit={{ height: 0, opacity: 0 }}
              transition={spring.smooth}
            >
              <div className="step__inner">{children}</div>
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </li>
  );
}
