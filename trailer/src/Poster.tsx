import type React from "react";
import { AbsoluteFill, Img, staticFile } from "remotion";
import { color, mono, sans } from "./theme";

/**
 * README thumbnail: a settled frame of the hero shot with a play button over it.
 * Refresh the background with: npx remotion still Trailer public/poster-bg.png --frame=262
 */
export const Poster: React.FC = () => (
  <AbsoluteFill>
    <Img src={staticFile("poster-bg.png")} style={{ width: 1920, height: 1080 }} />
    <AbsoluteFill style={{ background: "radial-gradient(ellipse 50% 50% at 50% 56%, rgba(0,0,0,0.55), rgba(0,0,0,0.15))" }} />
    <AbsoluteFill style={{ justifyContent: "center", alignItems: "center", flexDirection: "column", gap: 34, paddingTop: 120 }}>
      <div
        style={{
          width: 168,
          height: 168,
          borderRadius: 999,
          background: "rgba(250,250,250,0.96)",
          boxShadow: "0 30px 90px rgba(0,0,0,0.7), 0 0 0 10px rgba(255,255,255,0.08)",
          display: "flex",
          justifyContent: "center",
          alignItems: "center",
        }}
      >
        <svg width="62" height="70" viewBox="0 0 62 70" style={{ marginLeft: 10 }}>
          <path d="M6 4.5 L57 32.5 Q61 35 57 37.5 L6 65.5 Q2 67.5 2 63 V7 Q2 2.5 6 4.5 Z" fill="#0a0a0b" />
        </svg>
      </div>
      <div
        style={{
          display: "flex",
          gap: 18,
          alignItems: "baseline",
          padding: "18px 34px",
          borderRadius: 999,
          background: "rgba(28,28,30,0.85)",
          border: "1px solid rgba(255,255,255,0.14)",
          fontFamily: sans,
          fontSize: 36,
          fontWeight: 600,
          color: color.text,
        }}
      >
        Watch the trailer
        <span style={{ fontFamily: mono, fontSize: 30, fontWeight: 400, color: color.secondary }}>0:29</span>
      </div>
    </AbsoluteFill>
  </AbsoluteFill>
);
