import {AbsoluteFill, Easing, Img, interpolate, spring, staticFile, useVideoConfig} from "remotion";
import type {Props} from "./copy";

export const ink = "#062f37";
export const teal = "#087e72";
export const mint = "#79ffe5";
export const progress = (frame: number, start: number, length: number, easing = Easing.bezier(.22,.78,.24,1)) =>
  interpolate(frame, [start, start + length], [0, 1], {
    easing,
    extrapolateLeft: "clamp",
    extrapolateRight: "clamp",
  });
export const glide = (frame: number, start: number, length: number) =>
  progress(frame, start, length, Easing.bezier(.66,.02,.26,1));

export function usePop(frame: number, start: number) {
  const {fps} = useVideoConfig();
  return spring({frame: frame - start, fps, config: {damping: 20, stiffness: 215, mass: .8}});
}

export const Panorama = () => (
  <AbsoluteFill style={{background: "#e6f7f1"}}>
    <Img src={staticFile("railway.webp")} style={{width: "100%", height: "100%", objectFit: "cover", objectPosition: "86% 50%"}}/>
  </AbsoluteFill>
);

export const Brand = ({dark = false}: {dark?: boolean}) => (
  <div style={{display: "flex", position: "absolute", top: 65, left: 88, alignItems: "center", color: dark ? "white" : ink, gap: 15, font: "700 39px Segoe UI", letterSpacing: -1.4}}>
    <Img width={59} src={staticFile("swift.svg")}/> Snapling
  </div>
);

export const Screen = ({lang, name, width}: Props & {name: string; width: number}) => (
  <Img src={staticFile(`${name}-${lang}.png`)} style={{
    width, display: "block", borderRadius: 26,
    boxShadow: "0 48px 88px -30px #063e4870, 0 12px 30px #04303815, 0 0 0 2px #0c444610",
  }}/>
);

export const Point = ({x, y, press, inverse = false}: {x: number | string; y: number; press: number; inverse?: boolean}) => {
  const phase = progress(press, 0, 19);
  const down = Math.sin(Math.PI * progress(press, 0, 9, Easing.linear));
  return <div style={{position: "absolute", left: x, top: y, transform: `scale(${1 - .24 * down})`}}>
    {press >= 0 && press < 20 && <div style={{
      width: 118, height: 118, position: "absolute", top: -59, left: -59, borderRadius: "50%",
      border: `5px solid ${inverse ? mint : teal}`, background: "#31ecbe36",
      transform: `scale(${.15 + .85 * phase})`, opacity: 1 - phase ** 2,
    }}/>}
    <svg width="60" height="70" viewBox="0 0 60 70" style={{position:"absolute", left:-6, top:-6, filter:"drop-shadow(1px 6px 5px #042c3744)"}}>
      <path fill="#072636" stroke="white" strokeWidth="5" strokeLinejoin="round" d="M6 5 L10 55 L23 42 L34 63 L45 57 L34 37 L52 35 Z"/>
    </svg>
  </div>;
};

export const Keys = ({keys, dark = false}: {keys: string[]; dark?: boolean}) => (
  <div style={{display: "flex", gap: 20, color: dark ? mint : teal, font: "650 40px Segoe UI", alignItems: "center"}}>
    {keys.map(k => <span key={k} style={{
      display: "inline-flex", justifyContent: "center", alignItems: "center", minWidth: 84,
      boxSizing: "border-box", padding: "0 22px 5px", height: 82, background: dark ? "#c1fff4" : "white",
      border: `2px solid ${dark ? mint : "#99c7c1"}`, borderRadius: 17,
      color: ink, boxShadow: `0 7px 0 ${dark ? "#39ac9e" : "#8dbbb8"}`,
    }}>{k}</span>)}
  </div>
);

export const Message = ({lines, enter, dark = false, children}: {
  lines: string[]; enter: number; dark?: boolean; children?: React.ReactNode;
}) => (
  <div style={{position: "absolute", top: 340, left: 135, opacity: enter, transform: `translateY(${(1 - enter) * 46}px)`}}>
    <div style={{fontSize: 78, fontWeight: 700, lineHeight: 1.28, letterSpacing: -1.2}}>
      {lines.map((s, i) => <div key={i} style={{color: i === 0 ? (dark ? "#f2fffb" : ink) : (dark ? mint : teal)}}>{s}</div>)}
    </div>
    <div style={{marginTop: 53}}>{children}</div>
  </div>
);

// Slanted facets follow the sweep of the swift mark.
export function Fold({frame}: {frame: number}) {
  return <AbsoluteFill>
    {["#027777", "#35c7af", "#aaffdd"].map((color, i) => {
      const start = frame - 2 * i;
      const x1 = -450 + glide(start, 8, 16) * 2400;
      const x2 = -450 + glide(start, 0, 13) * 2400;
      return <AbsoluteFill key={color} style={{background: color,
        clipPath: `polygon(${x1}px 0, ${x2}px 0, ${x2 + 440}px 100%, ${x1 + 440}px 100%)`}}/>;
    })}
  </AbsoluteFill>;
}
