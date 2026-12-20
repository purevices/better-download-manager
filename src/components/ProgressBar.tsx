import { tr } from "../lib/appearance";
import { useEffect } from "react";
import { motion, useReducedMotion, useSpring, useTransform } from "motion/react";

export type BarState = "active" | "paused" | "queued" | "done" | "error";

/**
 * A 4px progress track whose fill chases each engine update with a velocity-preserving spring,
 * so 100 ms ticks read as continuous motion instead of jumps. Only `transform` animates.
 */
export function ProgressBar({
  value,
  state,
  height = 4,
  className = "",
}: {
  value: number | null; // 0..1, null = indeterminate
  state: BarState;
  height?: number;
  className?: string;
}) {
  const reduce = useReducedMotion();
  // spring.progress: duration 0.6 s, bounce 0 → stiffness (2π/0.6)² ≈ 109.7, damping 4π/0.6 ≈ 20.9
  const target = useSpring(value ?? 0, { stiffness: 109.7, damping: 20.9, mass: 1, restDelta: 0.0005 });
  const scaleX = useTransform(target, (v) => Math.max(0, Math.min(1, v)));

  useEffect(() => {
    if (value == null) return;
    if (reduce) target.jump(value);
    else target.set(value);
  }, [value, reduce, target]);

  return (
    <div className={`bar bar--${state} ${className}`} style={{ height }} role="progressbar" aria-label={tr("Progress")} aria-valuemin={0} aria-valuemax={100} aria-valuenow={value == null ? undefined : Math.round(value * 100)}>
      {value == null && state === "active" ? (
        <div className="bar__indeterminate" />
      ) : (
        <motion.div className="bar__fill" style={{ scaleX }}>
          {state === "active" && !reduce && <span className="bar__sheen" />}
        </motion.div>
      )}
    </div>
  );
}
