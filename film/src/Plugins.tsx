import {AbsoluteFill, useCurrentFrame} from "remotion";
import {copy, Props} from "./copy";
import {Brand, glide, Keys, Message, Panorama, Point, progress, Screen, teal, usePop} from "./parts";

export function Plugins({lang}: Props) {
  const f = useCurrentFrame();
  const strings = copy[lang];
  const pane = f < 41 ? "home" : f < 77 ? "plugins" : f < 116 ? "imported" : "transfer";
  const enter = usePop(f, pane === "home" ? 3 : pane === "plugins" ? 41 : pane === "imported" ? 77 : 116);
  const toTab = glide(f, 47, 23);
  const toRow = glide(f, 87, 19);
  const toPlugin = glide(f, 111, 10);
  const x = 1600 - 245 * glide(f, 14, 19) - 139 * toTab - 145 * toRow;
  const y = 945 - 232 * glide(f, 14, 19) - 467 * toTab + 244 * toRow;
  const width = pane === "transfer" ? 924 : 1000;
  return <AbsoluteFill>
    <Panorama/>
    <Brand/>
    {toPlugin < 1 && <Message lines={strings.launcher} enter={progress(f, 0, 12) * (1-toPlugin)}>
      {f < 41 ? <Keys keys={["Alt","Q"]}/> :
        <div style={{color:teal, fontSize:44, fontWeight:650, whiteSpace:"pre"}}>{strings.imported}</div>}
    </Message>}
    {toPlugin > 0 && <Message lines={strings.share} enter={toPlugin}>
      <svg width="260" height="85" viewBox="0 0 260 85" fill="none" stroke={teal} strokeWidth="6" strokeLinecap="round" strokeLinejoin="round">
        <rect x="9" y="10" width="96" height="58" rx="8"/><path d="M4 77h108"/>
        <rect x="198" y="5" width="47" height="75" rx="9"/><path d="M216 70h11"/>
        <g transform={`translate(${Math.sin(f/9)*5},0)`}><path d="M130 30h44l-9 -9M174 50h-44l9 9"/></g>
      </svg>
    </Message>}
    <div style={{position:"absolute", left:1295, top:540, opacity:enter,
      transform: `translate(-50%, -50%) scale(${.946 + .054 * enter})`}}>
      <Screen name={pane} lang={lang} width={width}/>
    </div>
    <div style={{opacity: progress(f,10,8)*(1-progress(f,116,10))}}>
      <Point x={x} y={y} press={f-(f < 63 ? 37 : f < 99 ? 73 : 112)}/>
    </div>
  </AbsoluteFill>;
}
