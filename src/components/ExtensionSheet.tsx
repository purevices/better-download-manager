import { useEffect, useMemo, useState, type ReactNode } from "react";
import { AnimatePresence, motion } from "motion/react";
import { Sheet } from "./Sheet";
import { Pressable, Segmented } from "./Controls";
import { Icon } from "./Icons";
import { getState, setState, useStore } from "../lib/store";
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
  if (!status || status.installed) return;
  try {
    localStorage.setItem(PROMPTED_KEY, "1");
  } catch {
    /* ignore */
  }
  const s = getState();
  if (!s.addOpen && !s.settingsOpen && !s.refreshId) setState({ extensionOpen: true });
}

async function copy(text: string, what: string) {
  try {
    await navigator.clipboard.writeText(text);
    toast({ title: `${what} copied`, kind: "info" });
  } catch {
    toast({ title: `Couldn't copy the ${what.toLowerCase()}`, kind: "error" });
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

  const installed = !!status?.installed;
  const connected = !!status?.connected;
  const active = !installed ? 1 : !connected ? 2 : 3;

  const install = async () => {
    setBusy(true);
    try {
      const next = await (await getApi()).setupExtension();
      setState({ extensionStatus: next });
    } catch (e) {
      toast({ title: "Setup failed", body: String(e), kind: "error" });
    } finally {
      setBusy(false);
    }
  };

  const openPage = async () => {
    if (!current) return;
    try {
      await (await getApi()).openBrowserExtensionsPage(current.key);
    } catch {
      copy(current.extensionsUrl, "Address");
    }
  };

  const remove = async () => {
    try {
      const next = await (await getApi()).removeExtensionRegistration();
      setState({ extensionStatus: next });
      toast({ title: "Browser connector removed", body: "Remove the extension from your browser too.", kind: "info" });
    } catch (e) {
      toast({ title: "Couldn't remove the connector", body: String(e), kind: "error" });
    }
  };

  return (
    <Sheet open={open} onClose={close} width={540} label="Connect your browser">
      <div className="add ext">
        <div className="sheet__header ext__header">
          <div className="ext__hero">
            <div className="ext__tile" aria-hidden="true">
              <Icon.Logo size={26} />
            </div>
            <div>
              <div className="sheet__title">Connect your browser</div>
              <div className="ext__lede">
                Send downloads from your browser straight here, with the cookies and referrer the site expects.
              </div>
            </div>
          </div>
          <button type="button" className="icon-btn" onClick={close} aria-label="Close">
            <Icon.X size={15} />
          </button>
        </div>

        <ol className="steps">
          <Step n={1} state={installed ? "done" : "active"} title="Install the connector" doneTitle="Connector installed">
            <p className="hint">
              Lets {browserList(status)} talk to this app. It only needs your user account, not admin rights, and opens no network
              ports.
            </p>
            <div className="steps__actions">
              <Pressable className="btn btn--primary btn--sm" onClick={install} disabled={busy}>
                {busy ? <span className="spinner" aria-hidden="true" /> : <Icon.Down size={14} />}
                {busy ? "Installing" : "Install"}
              </Pressable>
            </div>
          </Step>

          <Step
            n={2}
            state={connected ? "done" : active === 2 ? "active" : "todo"}
            title="Add the extension to your browser"
            doneTitle={`Extension added`}
          >
            {browsers.length > 1 && current && (
              <Segmented
                label="Browser"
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
                  Open <code className="kbd-code">{current?.extensionsUrl ?? "chrome://extensions"}</code>
                </span>
                <Pressable className="btn btn--ghost btn--sm howto__btn" onClick={openPage}>
                  Open <Icon.ArrowRight size={13} />
                </Pressable>
              </li>
              <li>
                <span className="howto__n">2</span>
                <span>
                  Turn on <strong>Developer mode</strong>
                </span>
              </li>
              <li>
                <span className="howto__n">3</span>
                <span>
                  Click <strong>Load unpacked</strong> and choose the extension folder
                </span>
                <Pressable
                  className="btn btn--ghost btn--sm howto__btn"
                  onClick={() => status && copy(status.extensionDir, "Folder path")}
                  title={status?.extensionDir}
                >
                  <Icon.Copy size={13} /> Copy path
                </Pressable>
              </li>
            </ol>
            <button type="button" className="link-btn" onClick={async () => (await getApi()).openExtensionFolder()}>
              <Icon.Folder size={13} /> Show the folder
            </button>
          </Step>

          <Step n={3} state={connected ? "done" : installed ? "active" : "todo"} title="Waiting for the extension" doneTitle="Connected" last>
            {!connected && (
              <div className="waiting">
                <span className="waiting__pulse" aria-hidden="true" />
                This step finishes on its own once the extension loads.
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
              Downloads you start in your browser now open here. Click the toolbar icon in your browser to see progress without
              leaving the page.
            </motion.div>
          )}
        </AnimatePresence>

        <div className="sheet__footer">
          <div>
            {installed && (
              <button type="button" className="link-btn link-btn--muted" onClick={remove}>
                Remove connector
              </button>
            )}
          </div>
          <div className="sheet__actions">
            <Pressable className={connected ? "btn btn--primary" : "btn btn--ghost"} onClick={close}>
              {connected ? "Done" : "Not now"}
            </Pressable>
          </div>
        </div>
      </div>
    </Sheet>
  );
}

function browserList(status: ExtensionStatus | null): string {
  const names = (status?.browsers ?? []).filter((b) => b.detected).map((b) => b.name);
  if (!names.length) return "Chrome, Edge, Brave, Vivaldi and Opera";
  if (names.length === 1) return names[0];
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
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
