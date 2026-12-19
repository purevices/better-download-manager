import { Composition, Still } from "remotion";
import { Poster } from "./Poster";
import { Trailer, TRAILER_FRAMES } from "./Trailer";

export const RemotionRoot: React.FC = () => {
  return (
    <>
      <Composition
        id="Trailer"
        component={Trailer}
        durationInFrames={TRAILER_FRAMES}
        fps={30}
        width={1920}
        height={1080}
      />
      <Still id="Poster" component={Poster} width={1920} height={1080} />
    </>
  );
};
