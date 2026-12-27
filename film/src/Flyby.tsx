import {AbsoluteFill, Easing} from "remotion";
import {ink, progress} from "./parts";

// A shallow bank along the lake, with independent wing tips and a short wake.
function path(t: number) {
  const x = -175 + t * 2350;
  const y = 800 + 191 * Math.sin(t * Math.PI) - 401 * t ** 7;
  const pitch = Math.atan((191 * Math.PI * Math.cos(t * Math.PI) - 2807 * t ** 6) / 2350);
  return {x, y, pitch};
}

export function Flyby({frame}: {frame: number}) {
  const t = progress(frame, 125, 52, Easing.bezier(.33,.25,.72,.68));
  if (t <= 0 || t >= 1) return null;
  const {x, y, pitch} = path(t);
  const span = 1.25 + Math.sin(t * Math.PI) * 1.1;
  const flap = Math.sin(6 * Math.PI * t) * (1 - t**4);
  const tip = 32 * flap;
  return <AbsoluteFill>
    <svg width={1920} height={1080}>
      {Array.from({length:20}, (_,i) => {
        const a = path(t - .012 * i);
        const b = path(t - .012 * (i+1));
        return <line key={i} x1={a.x} y1={a.y} x2={b.x} y2={b.y} stroke="white"
          strokeLinecap="round" strokeWidth={4-i*.16} opacity={.9-i*.044}/>;
      })}
      <g transform={`translate(${x},${y}) rotate(${pitch*180/Math.PI+14}) scale(${span}) translate(-34,-32)`}>
        <path fill="#008677" d={`M 9 ${48-tip*.58} L34 30 L41 35Z`}/>
        <path fill="#69ffe3" d={`M 5 ${8+tip} L40 25 L35 36Z`}/>
        <path fill={ink} d={`M 5 ${8+tip} L39 30 L33 33Z`}/>
        <path fill="white" d="M15 55L34 34L39.5 26.5Q43 20 50 20H58L52 24L47 34Q46 36 43 38Z"/>
      </g>
    </svg>
  </AbsoluteFill>;
}
