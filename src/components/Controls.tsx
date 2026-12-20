import { useId, type ReactNode } from "react";
import { AnimatePresence, motion } from "motion/react";
import { spring } from "../lib/motion";

export function navigateGroup(e: React.KeyboardEvent<HTMLButtonElement>) {
  const key = e.key;
  if (!["ArrowRight", "ArrowLeft", "ArrowUp", "ArrowDown", "Home", "End"].includes(key)) return;
  e.preventDefault();
  const list = Array.from(e.currentTarget.parentElement!.querySelectorAll<HTMLButtonElement>("button:not(:disabled)"));
  const rtl = document.documentElement.dir === "rtl";
  const delta = key === "ArrowDown" || key === (rtl ? "ArrowLeft" : "ArrowRight") ? 1 : -1;
  const next = key === "Home" ? 0 : key === "End" ? list.length - 1 : (list.indexOf(e.currentTarget) + delta + list.length) % list.length;
  list[next]?.focus();
  list[next]?.click();
}

export function Checkbox({
  checked,
  indeterminate,
  onChange,
  label,
}: {
  checked: boolean;
  indeterminate?: boolean;
  onChange: () => void;
  label: string;
}) {
  const on = checked || indeterminate;
  return (
    <motion.button
      type="button"
      role="checkbox"
      aria-checked={indeterminate ? "mixed" : checked}
      aria-label={label}
      className={`checkbox${on ? " checkbox--on" : ""}`}
      onClick={onChange}
      whileTap={{ scale: 0.86 }}
      transition={spring.micro}
    >
      <AnimatePresence initial={false}>
        {on && (
          <motion.svg
            key={indeterminate ? "ind" : "chk"}
            width="12"
            height="12"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth={3.2}
            strokeLinecap="round"
            strokeLinejoin="round"
            initial={{ opacity: 0, scale: 0.5 }}
            animate={{ opacity: 1, scale: 1 }}
            exit={{ opacity: 0, scale: 0.5, transition: { duration: 0.1 } }}
            transition={spring.micro}
          >
            {indeterminate ? (
              <path d="M6 12h12" />
            ) : (
              <motion.path d="m5 12.5 4.5 4.5L19 7.5" initial={{ pathLength: 0 }} animate={{ pathLength: 1 }} transition={{ duration: 0.2 }} />
            )}
          </motion.svg>
        )}
      </AnimatePresence>
    </motion.button>
  );
}

/** iOS-style switch. The thumb travels on a snappy spring and stretches slightly while pressed. */
export function Switch({ on, onChange, label, size = "md" }: { on: boolean; onChange: (v: boolean) => void; label: string; size?: "sm" | "md" }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={label}
      className={`switch switch--${size}${on ? " switch--on" : ""}`}
      onClick={() => onChange(!on)}
    >
      <motion.span
        className="switch__thumb"
        layout
        transition={spring.snappy}
        whileTap={{ scaleX: 1.18 }}
        style={{ originX: on ? 1 : 0 }}
      />
    </button>
  );
}

/** Segmented control with a sliding white thumb (shared layout animation). */
export function Segmented<T extends string>({
  value,
  options,
  onChange,
  size = "md",
  label,
}: {
  value: T;
  options: { value: T; label: ReactNode; title?: string }[];
  onChange: (v: T) => void;
  size?: "sm" | "md";
  label: string;
}) {
  const id = useId();
  return (
    <div className={`segmented segmented--${size}`} role="radiogroup" aria-label={label}>
      {options.map((o) => {
        const active = o.value === value;
        return (
          <button
            key={o.value}
            type="button"
            role="radio"
            tabIndex={active || (!options.some((option) => option.value === value) && o === options[0]) ? 0 : -1}
            onKeyDown={navigateGroup}
            aria-checked={active}
            title={o.title}
            className={`segmented__item${active ? " segmented__item--active" : ""}`}
            onClick={() => onChange(o.value)}
          >
            {active && <motion.span layoutId={`seg-thumb-${id}`} className="segmented__thumb" transition={spring.snappy} />}
            <span className="segmented__label">{o.label}</span>
          </button>
        );
      })}
    </div>
  );
}

/** Button with the 0.97 pressed-scale micro-interaction. */
export function Pressable({
  children,
  className = "",
  onClick,
  title,
  disabled,
  type = "button",
  ...rest
}: {
  children: ReactNode;
  className?: string;
  onClick?: (e: React.MouseEvent<HTMLButtonElement>) => void;
  title?: string;
  disabled?: boolean;
  type?: "button" | "submit";
  "aria-label"?: string;
  layoutId?: string;
}) {
  return (
    <motion.button
      type={type}
      className={className}
      onClick={onClick}
      title={title}
      disabled={disabled}
      whileTap={disabled ? undefined : { scale: 0.97 }}
      transition={spring.micro}
      {...rest}
    >
      {children}
    </motion.button>
  );
}
