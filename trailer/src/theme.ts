import { loadFont as loadInter } from "@remotion/google-fonts/Inter";
import { loadFont as loadMono } from "@remotion/google-fonts/GeistMono";
import { Easing } from "remotion";

// Same type pairing as the app: Inter for words, Geist Mono for numbers.
export const sans = loadInter("normal", {
  weights: ["400", "500", "600", "700"],
  subsets: ["latin"],
}).fontFamily;
export const mono = loadMono("normal", {
  weights: ["400", "500"],
  subsets: ["latin"],
}).fontFamily;

// Monochrome tokens from src/styles/tokens.css in the app.
export const color = {
  bg: "#000000",
  surface: "#111113",
  text: "#ededef",
  secondary: "#a1a1aa",
  tertiary: "#71717a",
  border: "rgba(255,255,255,0.12)",
  white: "#fafafa",
};

// iOS-style curves: a long, soft settle rather than a bounce.
export const easeOut = Easing.bezier(0.16, 1, 0.3, 1);
export const easeInOut = Easing.bezier(0.65, 0, 0.35, 1);

export const clamp = {
  extrapolateLeft: "clamp",
  extrapolateRight: "clamp",
} as const;

// Screenshots are captured at 2x from a 1180x740 window.
export const SHOT_W = 2360;
export const SHOT_H = 1480;
