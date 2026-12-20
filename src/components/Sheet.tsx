import { useEffect, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { AnimatePresence, motion } from "motion/react";
import { spring } from "../lib/motion";

/**
 * Modal glass sheet over a smoke scrim. With `layoutId` it morphs out of (and back into)
 * the control that launched it, like an iOS sheet growing from its button.
 */
export function Sheet({
  open,
  onClose,
  layoutId,
  width = 520,
  label,
  children,
}: {
  open: boolean;
  onClose: () => void;
  layoutId?: string;
  width?: number;
  label: string;
  children: ReactNode;
}) {
  const panel = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  close.current = onClose;

  useEffect(() => {
    if (!open) return;
    const prev = document.activeElement as HTMLElement | null;
    const root = document.getElementById("root");
    if (root) root.inert = true;
    panel.current?.focus({ preventScroll: true });
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        close.current();
      } else if (e.key === "Tab" && panel.current) {
        // keep focus inside the sheet
        const f = Array.from(panel.current.querySelectorAll<HTMLElement>(
          'button:not([disabled]), input:not([disabled]), textarea:not([disabled]), select:not([disabled]), a[href], summary, [tabindex]:not([tabindex="-1"])',
        )).filter((item) => item.tabIndex >= 0 && item.getClientRects().length > 0);
        if (!f.length) return;
        const first = f[0];
        const last = f[f.length - 1];
        if (e.shiftKey && (document.activeElement === first || document.activeElement === panel.current)) {
          e.preventDefault();
          last.focus();
        } else if (!e.shiftKey && document.activeElement === last) {
          e.preventDefault();
          first.focus();
        }
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      if (root) root.inert = false;
      prev?.focus?.({ preventScroll: true });
    };
  }, [open]);

  return createPortal(
    <AnimatePresence>
      {open && (
        <div className="sheet-root" key="sheet">
          <motion.div
            className="scrim"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1, transition: { duration: 0.22 } }}
            exit={{ opacity: 0, transition: { duration: 0.16 } }}
            onMouseDown={onClose}
          />
          <motion.div
            ref={panel}
            className="glass sheet"
            role="dialog"
            tabIndex={-1}
            aria-modal="true"
            aria-label={label}
            layoutId={layoutId}
            style={{ width, borderRadius: 20 }}
            initial={layoutId ? undefined : { opacity: 0, scale: 0.96, y: 12 }}
            animate={layoutId ? undefined : { opacity: 1, scale: 1, y: 0 }}
            exit={layoutId ? undefined : { opacity: 0, scale: 0.98, y: 6, transition: { duration: 0.16 } }}
            transition={spring.sheet}
          >
            <motion.div
              className="sheet__content"
              initial={{ opacity: 0 }}
              animate={{ opacity: 1, transition: { duration: 0.2, delay: layoutId ? 0.1 : 0 } }}
              exit={{ opacity: 0, transition: { duration: 0.06 } }}
            >
              {children}
            </motion.div>
          </motion.div>
        </div>
      )}
    </AnimatePresence>,
    document.body,
  );
}
