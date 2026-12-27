import {Composition} from "remotion";
import {Film} from "./Film";

export const Root: React.FC = () => (
  <>
    {(["zh", "en", "ja", "ko"] as const).map((lang) => (
      <Composition
        key={lang}
        id={`Snapling-${lang}`}
        component={Film}
        durationInFrames={660}
        fps={30}
        width={1920}
        height={1080}
        defaultProps={{lang}}
      />
    ))}
  </>
);
