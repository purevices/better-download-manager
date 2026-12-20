import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { AnimatePresence, motion } from "motion/react";
import { spring } from "../lib/motion";

export interface Anchor {
  x: number;
  y: number;
  /** The trigger handles its own click, including a second click to close. */
  trigger?: HTMLElement;
  /** Width of the anchoring element, used for right alignment. */
  w?: number;
  align?: "start" | "end";
}

/** Floating glass surface (menus, dropdowns). Appears near-instantly, as menus should. */
export function Popover({
  open,
  anchor,
  onClose,
  children,
  minWidth = 200,
}: {
  open: boolean;
  anchor: Anchor | null;
  onClose: () => void;
  children: ReactNode;
  minWidth?: number;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ left: number; top: number; origin: string } | null>(null);

  useLayoutEffect(() => {
    if (!open || !anchor) return;
    const el = ref.current;
    const w = el?.offsetWidth ?? minWidth;
    const h = el?.offsetHeight ?? 200;
    let left = anchor.align === "end" ? anchor.x + (anchor.w ?? 0) - w : anchor.x;
    let top = anchor.y;
    let originY = "top";
    if (left + w > window.innerWidth - 8) left = window.innerWidth - w - 8;
    if (left < 8) left = 8;
    if (top + h > window.innerHeight - 8) {
      top = Math.max(8, anchor.y - h - 8);
      originY = "bottom";
    }
    setPos({ left, top, origin: `${anchor.align === "end" ? "right" : "left"} ${originY}` });
  }, [open, anchor, minWidth]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    const onDown = (e: PointerEvent) => {
      if (anchor?.trigger?.contains(e.target as Node)) return;
      if (ref.current && !ref.current.contains(e.target as Node)) onClose();
    };
    const onBlur = () => onClose();
    window.addEventListener("keydown", onKey);
    window.addEventListener("pointerdown", onDown, true);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("pointerdown", onDown, true);
      window.removeEventListener("blur", onBlur);
    };
  }, [open, onClose, anchor?.trigger]);

  return createPortal(
    <AnimatePresence>
      {open && anchor && (
        <motion.div
          ref={ref}
          className="glass popover"
          role="menu"
          style={{
            left: pos?.left ?? anchor.x,
            top: pos?.top ?? anchor.y,
            minWidth,
            transformOrigin: pos?.origin ?? "left top",
            visibility: pos ? "visible" : "hidden",
          }}
          initial={{ opacity: 0, scale: 0.97 }}
          animate={{ opacity: 1, scale: 1, transition: spring.micro }}
          exit={{ opacity: 0, scale: 0.98, transition: { duration: 0.1 } }}
          onContextMenu={(e) => e.preventDefault()}
        >
          {children}
        </motion.div>
      )}
    </AnimatePresence>,
    document.body,
  );
}

export function MenuItem({
  icon,
  label,
  hint,
  onSelect,
  danger,
  disabled,
  checked,
}: {
  icon?: ReactNode;
  label: string;
  hint?: string;
  onSelect: () => void;
  danger?: boolean;
  disabled?: boolean;
  checked?: boolean;
}) {
  return (
    <button
      type="button"
      role="menuitem"
      className={`menu-item${danger ? " menu-item--danger" : ""}`}
      disabled={disabled}
      onClick={onSelect}
    >
      <span className="menu-item__icon">{icon}</span>
      <span className="menu-item__label">{label}</span>
      {checked && <span className="menu-item__check">✓</span>}
      {hint && <span className="menu-item__hint">{hint}</span>}
    </button>
  );
}

export function MenuSeparator() {
  return <div className="menu-sep" role="separator" />;
}

export function MenuLabel({ children }: { children: ReactNode }) {
  return <div className="menu-label">{children}</div>;
}
