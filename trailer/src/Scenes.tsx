import type React from "react";
import { AbsoluteFill, Img, interpolate, staticFile, useCurrentFrame, useVideoConfig } from "remotion";
import { clamp, color, easeOut, mono, sans } from "./theme";
import { Feature, LogoMark, Reveal, Shot } from "./ui";

const center: React.CSSProperties = {
  justifyContent: "center",
  alignItems: "center",
  fontFamily: sans,
};

export const Intro: React.FC = () => (
  <AbsoluteFill style={{ ...center, gap: 54, flexDirection: "column" }}>
    <LogoMark size={210} start={4} />
    <Reveal delay={34}>
      <div
        style={{
          fontSize: 88,
          fontWeight: 600,
          letterSpacing: "-0.04em",
          color: color.text,
        }}
      >
        Better Download Manager
      </div>
    </Reveal>
    <Reveal delay={44} style={{ marginTop: -30 }}>
      <div style={{ fontFamily: mono, fontSize: 28, letterSpacing: "0.1em", color: color.tertiary }}>
        FOR WINDOWS
      </div>
    </Reveal>
  </AbsoluteFill>
);

export const Statement: React.FC = () => {
  const words = [
    { w: "Downloads,", c: color.text },
    { w: "done", c: color.secondary },
    { w: "properly.", c: color.secondary },
  ];
  return (
    <AbsoluteFill style={{ ...center }}>
      <div style={{ display: "flex", gap: 40, fontSize: 150, fontWeight: 600, letterSpacing: "-0.05em" }}>
        {words.map(({ w, c }, i) => (
          <Reveal key={w} delay={3 + i * 6} distance={40}>
            <span style={{ color: c }}>{w}</span>
          </Reveal>
        ))}
      </div>
    </AbsoluteFill>
  );
};

export const Hero: React.FC = () => (
  <AbsoluteFill style={{ fontFamily: sans }}>
    <div style={{ position: "absolute", top: 82, left: 0, right: 0, textAlign: "center" }}>
      <Reveal delay={2}>
        <div style={{ fontSize: 76, fontWeight: 600, letterSpacing: "-0.035em", color: color.text }}>
          Everything at a glance.
        </div>
      </Reveal>
    </div>
    <Shot
      src="main.png"
      width={1560}
      height={980}
      style={{ left: 180, top: 218 }}
      from={{ x: 1180, y: 740, s: 0.661 }}
      to={{ x: 1080, y: 600, s: 0.75 }}
      delay={8}
    />
  </AbsoluteFill>
);

const SpeedPill: React.FC = () => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const enter = interpolate(frame, [22, 22 + 0.8 * fps], [0, 1], { ...clamp, easing: easeOut });
  const value = interpolate(frame, [22, 22 + 2.6 * fps], [0, 107.4], { ...clamp, easing: easeOut });
  return (
    <div
      style={{
        position: "absolute",
        left: 48,
        bottom: 48,
        display: "flex",
        alignItems: "baseline",
        gap: 14,
        padding: "22px 34px",
        borderRadius: 999,
        background: "rgba(28,28,30,0.82)",
        border: "1px solid rgba(255,255,255,0.14)",
        boxShadow: "0 20px 60px rgba(0,0,0,0.6), inset 0 1px 0 rgba(255,255,255,0.08)",
        backdropFilter: "blur(24px)",
        fontFamily: mono,
        color: color.white,
        opacity: enter,
        translate: `0 ${(1 - enter) * 30}px`,
      }}
    >
      <span style={{ fontSize: 40, color: color.secondary }}>↓</span>
      <span style={{ fontSize: 64, fontWeight: 500, fontVariantNumeric: "tabular-nums" }}>{value.toFixed(1)}</span>
      <span style={{ fontSize: 34, color: color.secondary }}>MB/s</span>
    </div>
  );
};

export const Speed: React.FC = () => (
  <Feature
    index="01"
    label="Speed"
    side="left"
    title={
      <>
        Up to 16
        <br />
        connections
        <br />
        per file.
      </>
    }
    body="Each file is split into parts that download side by side, then stitched back together."
    shot={
      <Shot
        src="connections.png"
        width={1200}
        height={800}
        style={{ left: 800, top: 140 }}
        from={{ x: 900, y: 1180, s: 0.64 }}
        to={{ x: 870, y: 1160, s: 0.7 }}
      >
        <SpeedPill />
      </Shot>
    }
  />
);

export const Network: React.FC = () => (
  <Feature
    index="02"
    label="Network"
    side="right"
    title={
      <>
        Knows what&apos;s
        <br />
        slowing you
        <br />
        down.
      </>
    }
    body="Live Wi-Fi diagnostics show whether your network, the server or your plan is the limit."
    shot={
      <Shot
        src="connections.png"
        width={1100}
        height={800}
        style={{ left: -60, top: 140 }}
        from={{ x: 1980, y: 1180, s: 1.25 }}
        to={{ x: 2010, y: 1190, s: 1.42 }}
      />
    }
  />
);

export const Pieces: React.FC = () => (
  <Feature
    index="03"
    label="Progress"
    side="left"
    title={
      <>
        Watch every
        <br />
        piece land.
      </>
    }
    body="Segments fill in live as each connection finishes its share."
    shot={
      <Shot
        src="progress.png"
        width={1200}
        height={800}
        style={{ left: 800, top: 140 }}
        from={{ x: 760, y: 1110, s: 0.76 }}
        to={{ x: 740, y: 1110, s: 0.84 }}
      />
    }
  />
);

const Popup: React.FC = () => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const p = interpolate(frame, [26, 26 + 1.1 * fps], [0, 1], { ...clamp, easing: easeOut });
  return (
    <div
      style={{
        position: "absolute",
        left: 790,
        top: 260,
        width: 440,
        height: 584,
        borderRadius: 24,
        overflow: "hidden",
        border: "1px solid rgba(255,255,255,0.16)",
        boxShadow: "0 0 0 1px #000, 0 50px 120px rgba(0,0,0,0.85)",
        opacity: p,
        translate: `${(1 - p) * 80}px ${(1 - p) * 40}px`,
        scale: `${0.92 + 0.08 * p}`,
      }}
    >
      <Img src={staticFile("popup.png")} style={{ width: 440, height: 584 }} />
    </div>
  );
};

export const Browser: React.FC = () => (
  <Feature
    index="04"
    label="Browser"
    side="right"
    title={
      <>
        Works with
        <br />
        your browser.
      </>
    }
    body="Chrome, Edge, Brave, Vivaldi and Opera, with the cookies and referrer each site expects."
    shot={
      <>
        <Shot
          src="extension.png"
          width={1040}
          height={760}
          style={{ left: -40, top: 160 }}
          from={{ x: 1180, y: 740, s: 0.72 }}
          to={{ x: 1150, y: 730, s: 0.8 }}
        />
        <Popup />
      </>
    }
  />
);

export const Outro: React.FC = () => {
  const frame = useCurrentFrame();
  const { durationInFrames } = useVideoConfig();
  const out = interpolate(frame, [durationInFrames - 18, durationInFrames - 1], [1, 0], clamp);
  return (
    <AbsoluteFill style={{ ...center, flexDirection: "column", gap: 40, opacity: out }}>
      <LogoMark size={170} start={2} />
      <Reveal delay={12}>
        <div style={{ fontSize: 96, fontWeight: 600, letterSpacing: "-0.045em", color: color.text }}>
          Better Download Manager
        </div>
      </Reveal>
      <Reveal delay={18} style={{ marginTop: -14 }}>
        <div style={{ fontSize: 40, color: color.secondary }}>Free and open source, for Windows.</div>
      </Reveal>
      <Reveal delay={26} style={{ marginTop: 20 }}>
        <div
          style={{
            fontFamily: mono,
            fontSize: 30,
            color: color.text,
            padding: "18px 34px",
            borderRadius: 999,
            border: "1px solid rgba(255,255,255,0.14)",
            background: "rgba(255,255,255,0.04)",
          }}
        >
          github.com/purevices/better-download-manager
        </div>
      </Reveal>
    </AbsoluteFill>
  );
};
