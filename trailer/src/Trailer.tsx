import type React from "react";
import { linearTiming, TransitionSeries } from "@remotion/transitions";
import type { TransitionPresentationComponentProps } from "@remotion/transitions";
import { AbsoluteFill } from "remotion";
import { easeInOut } from "./theme";
import { Backdrop } from "./ui";
import { Soundtrack } from "./Soundtrack";
import { Browser, Hero, Intro, Network, Outro, Pieces, Speed, Statement } from "./Scenes";

/** Cross-dissolve with a touch of blur and depth, like an iOS view change. */
const SoftCut: React.FC<TransitionPresentationComponentProps<Record<string, never>>> = ({
  children,
  presentationDirection,
  presentationProgress: p,
}) => {
  const entering = presentationDirection === "entering";
  const k = entering ? 1 - p : p;
  return (
    <AbsoluteFill
      style={{
        opacity: entering ? p : 1 - p,
        scale: `${entering ? 1 + 0.03 * k : 1 - 0.03 * k}`,
        filter: `blur(${k * 14}px)`,
      }}
    >
      {children}
    </AbsoluteFill>
  );
};

const cut = { component: SoftCut, props: {} as Record<string, never> };
const timing = linearTiming({ durationInFrames: 18, easing: easeInOut });

export const TRAILER_FRAMES = 105 + 70 + 150 + 140 + 115 + 120 + 150 + 140 - 7 * 18;

export const Trailer: React.FC = () => (
  <AbsoluteFill>
    <Backdrop />
    <Soundtrack />
    <TransitionSeries>
      <TransitionSeries.Sequence name="Intro" durationInFrames={105}>
        <Intro />
      </TransitionSeries.Sequence>
      <TransitionSeries.Transition presentation={cut} timing={timing} />
      <TransitionSeries.Sequence name="Statement" durationInFrames={70}>
        <Statement />
      </TransitionSeries.Sequence>
      <TransitionSeries.Transition presentation={cut} timing={timing} />
      <TransitionSeries.Sequence name="Hero" durationInFrames={150}>
        <Hero />
      </TransitionSeries.Sequence>
      <TransitionSeries.Transition presentation={cut} timing={timing} />
      <TransitionSeries.Sequence name="Speed" durationInFrames={140}>
        <Speed />
      </TransitionSeries.Sequence>
      <TransitionSeries.Transition presentation={cut} timing={timing} />
      <TransitionSeries.Sequence name="Network" durationInFrames={115}>
        <Network />
      </TransitionSeries.Sequence>
      <TransitionSeries.Transition presentation={cut} timing={timing} />
      <TransitionSeries.Sequence name="Pieces" durationInFrames={120}>
        <Pieces />
      </TransitionSeries.Sequence>
      <TransitionSeries.Transition presentation={cut} timing={timing} />
      <TransitionSeries.Sequence name="Browser" durationInFrames={150}>
        <Browser />
      </TransitionSeries.Sequence>
      <TransitionSeries.Transition presentation={cut} timing={timing} />
      <TransitionSeries.Sequence name="Outro" durationInFrames={140}>
        <Outro />
      </TransitionSeries.Sequence>
    </TransitionSeries>
  </AbsoluteFill>
);
