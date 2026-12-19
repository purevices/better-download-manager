// Spring tokens from the design research: Apple's (duration, bounce) model, which Motion
// accepts directly as visualDuration + bounce. Bounce stays 0 except for gestures that carry momentum.
import type { Transition } from "motion/react";

export const spring = {
  micro: { type: "spring", visualDuration: 0.25, bounce: 0 },
  snappy: { type: "spring", visualDuration: 0.3, bounce: 0 },
  smooth: { type: "spring", visualDuration: 0.35, bounce: 0 },
  sheet: { type: "spring", visualDuration: 0.45, bounce: 0.12 },
  fling: { type: "spring", visualDuration: 0.5, bounce: 0.15 },
  progress: { type: "spring", visualDuration: 0.6, bounce: 0 },
} satisfies Record<string, Transition>;

export const fade = { duration: 0.15, ease: [0.2, 0, 0, 1] } satisfies Transition;
export const exitFast = { duration: 0.16, ease: [0.4, 0, 1, 1] } satisfies Transition;
