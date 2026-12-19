import type React from "react";
import { Audio } from "@remotion/media";
import { staticFile } from "remotion";

// Original score and effects, synthesised by scripts/make-audio.mjs.
// The whoosh peaks 0.55 s into its file, so it starts 7 frames before each cut's midpoint.
const CUTS = [87, 139, 271, 393, 490, 592, 724];
const WHOOSH_LEAD = 7;

export const Soundtrack: React.FC = () => (
  <>
    <Audio name="Score" src={staticFile("audio/music.wav")} volume={0.62} />

    <Audio name="Logo shimmer" src={staticFile("audio/shimmer.wav")} from={14} volume={0.32} />
    <Audio name="Outro shimmer" src={staticFile("audio/shimmer.wav")} from={732} volume={0.26} />

    <Audio name="Whoosh 1" src={staticFile("audio/whoosh.wav")} from={CUTS[0] + 9 - WHOOSH_LEAD} volume={0.34} />
    <Audio name="Whoosh 2" src={staticFile("audio/whoosh.wav")} from={CUTS[1] + 9 - WHOOSH_LEAD} volume={0.38} />
    <Audio name="Whoosh 3" src={staticFile("audio/whoosh.wav")} from={CUTS[2] + 9 - WHOOSH_LEAD} volume={0.32} />
    <Audio name="Whoosh 4" src={staticFile("audio/whoosh.wav")} from={CUTS[3] + 9 - WHOOSH_LEAD} volume={0.32} />
    <Audio name="Whoosh 5" src={staticFile("audio/whoosh.wav")} from={CUTS[4] + 9 - WHOOSH_LEAD} volume={0.32} />
    <Audio name="Whoosh 6" src={staticFile("audio/whoosh.wav")} from={CUTS[5] + 9 - WHOOSH_LEAD} volume={0.32} />
    <Audio name="Whoosh 7" src={staticFile("audio/whoosh.wav")} from={CUTS[6] + 9 - WHOOSH_LEAD} volume={0.22} />

    <Audio name="Word tick 1" src={staticFile("audio/tick.wav")} from={CUTS[0] + 4} volume={0.16} />
    <Audio name="Word tick 2" src={staticFile("audio/tick.wav")} from={CUTS[0] + 10} volume={0.14} />
    <Audio name="Word tick 3" src={staticFile("audio/tick.wav")} from={CUTS[0] + 16} volume={0.14} />
    <Audio name="Speed pill tick" src={staticFile("audio/tick.wav")} from={CUTS[2] + 23} volume={0.2} />
    <Audio name="Popup tick" src={staticFile("audio/tick.wav")} from={CUTS[5] + 28} volume={0.2} />
    <Audio name="Link tick" src={staticFile("audio/tick.wav")} from={CUTS[6] + 27} volume={0.16} />
  </>
);
