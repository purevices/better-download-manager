import type React from "react";
import {
  AbsoluteFill,
  Img,
  interpolate,
  staticFile,
  useCurrentFrame,
  useVideoConfig,
} from "remotion";
import { clamp, color, easeInOut, easeOut, mono, sans, SHOT_H, SHOT_W } from "./theme";

/** Fades, lifts and un-blurs its children in, starting `delay` frames into the scene. */
export const Reveal: React.FC<{
  delay?: number;
  distance?: number;
  children: React.ReactNode;
  style?: React.CSSProperties;
}> = ({ delay = 0, distance = 28, children, style }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const p = interpolate(frame, [delay, delay + 0.9 * fps], [0, 1], {
    ...clamp,
    easing: easeOut,
  });
  return (
    <div
      style={{
        opacity: p,
        translate: `0 ${(1 - p) * distance}px`,
        filter: `blur(${(1 - p) * 10}px)`,
        ...style,
      }}
    >
      {children}
    </div>
  );
};

/** Slow-drifting soft light behind everything, so black never looks flat. */
export const Backdrop: React.FC = () => {
  const frame = useCurrentFrame();
  const { durationInFrames } = useVideoConfig();
  const x = interpolate(frame, [0, durationInFrames], [38, 62]);
  const y = interpolate(frame, [0, durationInFrames], [30, 46]);
  return (
    <AbsoluteFill
      style={{
        backgroundColor: color.bg,
        backgroundImage: `radial-gradient(ellipse 60% 55% at ${x}% ${y}%, rgba(255,255,255,0.075), rgba(255,255,255,0) 70%)`,
      }}
    />
  );
};

type Focus = { x: number; y: number; s: number };

/**
 * A screenshot inside a rounded window frame. The camera moves from `from` to `to`
 * over the scene: x/y are the screenshot pixel kept at the frame centre, s its scale.
 */
export const Shot: React.FC<{
  src: string;
  width: number;
  height: number;
  from: Focus;
  to: Focus;
  style?: React.CSSProperties;
  delay?: number;
  children?: React.ReactNode;
}> = ({ src, width, height, from, to, style, delay = 4, children }) => {
  const frame = useCurrentFrame();
  const { fps, durationInFrames } = useVideoConfig();
  const t = interpolate(frame, [0, durationInFrames], [0, 1], {
    ...clamp,
    easing: easeInOut,
  });
  const s = from.s + (to.s - from.s) * t;
  const fx = from.x + (to.x - from.x) * t;
  const fy = from.y + (to.y - from.y) * t;
  const enter = interpolate(frame, [delay, delay + 1.1 * fps], [0, 1], {
    ...clamp,
    easing: easeOut,
  });
  return (
    <div
      style={{
        position: "absolute",
        width,
        height,
        borderRadius: 26,
        overflow: "hidden",
        backgroundColor: "#0a0a0b",
        border: `1px solid ${color.border}`,
        boxShadow:
          "0 0 0 1px rgba(0,0,0,0.8), 0 50px 140px rgba(0,0,0,0.75), inset 0 1px 0 rgba(255,255,255,0.06)",
        opacity: enter,
        translate: `0 ${(1 - enter) * 70}px`,
        scale: `${0.94 + 0.06 * enter}`,
        ...style,
      }}
    >
      <Img
        src={staticFile(src)}
        style={{
          position: "absolute",
          left: 0,
          top: 0,
          width: SHOT_W,
          height: SHOT_H,
          maxWidth: "none",
          transformOrigin: "0 0",
          translate: `${width / 2 - fx * s}px ${height / 2 - fy * s}px`,
          scale: `${s}`,
        }}
      />
      {children}
    </div>
  );
};

export const Kicker: React.FC<{ index: string; label: string }> = ({ index, label }) => (
  <div
    style={{
      fontFamily: mono,
      fontSize: 26,
      letterSpacing: "0.08em",
      textTransform: "uppercase",
      color: color.tertiary,
      display: "flex",
      gap: 18,
    }}
  >
    <span style={{ color: color.white }}>{index}</span>
    <span>{label}</span>
  </div>
);

/** Text column plus a framed screenshot: the layout shared by the feature scenes. */
export const Feature: React.FC<{
  index: string;
  label: string;
  title: React.ReactNode;
  body: string;
  side: "left" | "right";
  shot: React.ReactNode;
}> = ({ index, label, title, body, side, shot }) => {
  const textLeft = side === "left" ? 130 : 1240;
  return (
    <AbsoluteFill>
      {shot}
      <div
        style={{
          position: "absolute",
          left: textLeft,
          top: 0,
          bottom: 0,
          width: 600,
          display: "flex",
          flexDirection: "column",
          justifyContent: "center",
          gap: 34,
          fontFamily: sans,
        }}
      >
        <Reveal delay={2}>
          <Kicker index={index} label={label} />
        </Reveal>
        <Reveal delay={7}>
          <div
            style={{
              fontSize: 84,
              lineHeight: 1.02,
              fontWeight: 600,
              letterSpacing: "-0.035em",
              color: color.text,
            }}
          >
            {title}
          </div>
        </Reveal>
        <Reveal delay={13}>
          <div style={{ fontSize: 34, lineHeight: 1.4, color: color.secondary }}>{body}</div>
        </Reveal>
      </div>
    </AbsoluteFill>
  );
};

/** The app mark, drawn on: the ring fills to 70% and the arrow drops in. */
export const LogoMark: React.FC<{ size: number; start?: number }> = ({ size, start = 0 }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const tile = interpolate(frame, [start, start + 0.8 * fps], [0, 1], { ...clamp, easing: easeOut });
  const arc = interpolate(frame, [start + 8, start + 8 + 1.1 * fps], [0, 70], { ...clamp, easing: easeOut });
  const arrow = interpolate(frame, [start + 18, start + 18 + 0.8 * fps], [0, 1], { ...clamp, easing: easeOut });
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 1024 1024"
      style={{ opacity: tile, scale: `${0.82 + 0.18 * tile}`, overflow: "visible" }}
    >
      <defs>
        <linearGradient id="tile" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#2A2A2E" />
          <stop offset="0.55" stopColor="#111113" />
          <stop offset="1" stopColor="#08080A" />
        </linearGradient>
        <linearGradient id="edge" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#FFFFFF" stopOpacity="0.22" />
          <stop offset="0.35" stopColor="#FFFFFF" stopOpacity="0.05" />
          <stop offset="1" stopColor="#FFFFFF" stopOpacity="0.02" />
        </linearGradient>
      </defs>
      <rect width="1024" height="1024" rx="232" fill="url(#tile)" />
      <rect x="3" y="3" width="1018" height="1018" rx="229" fill="none" stroke="url(#edge)" strokeWidth="6" />
      <g fill="none" strokeLinecap="round" strokeLinejoin="round">
        <circle cx="512" cy="512" r="304" stroke="#FFFFFF" strokeOpacity="0.17" strokeWidth="70" />
        <circle
          cx="512"
          cy="512"
          r="304"
          stroke="#FAFAFA"
          strokeWidth="70"
          pathLength={100}
          strokeDasharray={`${arc} 100`}
          transform="rotate(-90 512 512)"
          opacity={arc > 0.5 ? 1 : 0}
        />
        <path
          d="M512 358V646M404 540L512 648L620 540"
          stroke="#FAFAFA"
          strokeWidth="72"
          style={{ opacity: arrow, translate: `0 ${(1 - arrow) * -60}px` }}
        />
      </g>
    </svg>
  );
};
