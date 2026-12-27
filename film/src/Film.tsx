import {AbsoluteFill, Sequence, staticFile, useCurrentFrame} from "remotion";
import {Audio} from "@remotion/media";
import {copy, Props} from "./copy";
import {Fold} from "./parts";
import {Selection} from "./Selection";
import {Capture} from "./Capture";
import {Plugins} from "./Plugins";
import {Finish} from "./Finish";

function Transition() {
  return <Fold frame={useCurrentFrame()}/>;
}

const shots = [
  {start:0, Scene:Selection},
  {start:183, Scene:Capture},
  {start:376, Scene:Plugins},
  {start:551, Scene:Finish},
];

export const Film = ({lang}: Props) => (
  <AbsoluteFill lang={lang} style={{background:"#ecfaf4",fontFamily:`"${copy[lang].font}", "Microsoft YaHei", sans-serif`}}>
    {shots.map(({start, Scene},i) => (
      <Sequence key={start} name={Scene.name} from={start} durationInFrames={(shots[i+1]?.start ?? 660)-start}>
        <Scene lang={lang}/>
      </Sequence>
    ))}
    {shots.slice(1).map(({start}) => (
      <Sequence name="Fold" key={start} from={start-12} durationInFrames={28}>
        <Transition/>
      </Sequence>
    ))}
    <Audio src={staticFile("flight.m4a")}/>
  </AbsoluteFill>
);
