import {AbsoluteFill, useCurrentFrame} from "remotion";
import {Flyby} from "./Flyby";
import {copy, Props} from "./copy";
import {Brand, glide, ink, Panorama, Point, progress, Screen, teal, usePop} from "./parts";

export function Selection({lang}: Props) {
  const f = useCurrentFrame();
  const intro = usePop(f, 0);
  const selection = glide(f, 10, 32);
  const click = progress(f, 48, 8) - progress(f, 62, 15);
  const open = usePop(f, 54);
  const raise = glide(f, 48, 18);
  const english = lang !== "en";
  const source = english
    ? "Select text and click the middle mouse button to translate it."
    : "选中文字，按一下鼠标中键即可翻译。";

  return <AbsoluteFill>
    <Panorama/>
    <Brand/>
    <AbsoluteFill style={{alignItems: "center", top: 360 - raise * 215}}>
      <div style={{display: "flex", alignItems: "center", gap: 30, height: 114, color: ink,
        fontWeight: 700, fontSize: lang === "ko" ? 75 : 84, letterSpacing: -1.4, opacity: intro,
        transform: `translateY(${(1 - intro)*40}px)`}}>
        {copy[lang].select}
        <svg width="70" height="97" viewBox="0 0 70 97" style={{transform: `scale(${1 - click*.1})`}}>
          <rect x="4" y="4" width="62" height="89" rx="31" stroke={teal} fill="white" strokeWidth="6"/>
          <path stroke={teal} strokeWidth="4" d="M35 4v42M6 46h58"/>
          <rect x="26" y="13" width="18" height="31" rx="9" fill={click > .3 ? "#f06c3a" : teal} stroke="white" strokeWidth="3"/>
        </svg>
      </div>
      <div style={{position: "relative", marginTop: 42, padding: "9px 16px", color: ink,
        font: english ? "italic 52px/1.25 Georgia" : "500 57px/1.25 Microsoft YaHei", whiteSpace: "nowrap"}}>
        <AbsoluteFill style={{backgroundColor: "#72efd0", width: `${selection * 100}%`}}/>
        <span style={{position: "relative"}}>{source}</span>
        <div style={{opacity:1-progress(f, 85, 14)}}>
          <Point x={`${selection*100}%`} y={57 + glide(f, 53, 32)*110} press={f-49}/>
        </div>
      </div>
      <div style={{marginTop: 47, opacity: open, transformOrigin: "80% 0%",
        transform: `translateY(${60 * (1 - open)}px) scale(${.88 + .12 * open})`}}>
        <Screen lang={lang} name="reading" width={894}/>
      </div>
    </AbsoluteFill>
    <Flyby frame={f}/>
  </AbsoluteFill>;
}
