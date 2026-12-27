import {AbsoluteFill, Img, staticFile, useCurrentFrame} from "remotion";
import {copy, Props} from "./copy";
import {glide, ink, Panorama, progress, teal, usePop} from "./parts";

// The planes meet at the vertices of the existing swift mark.
function Swift({frame: f}: {frame: number}) {
  const fold = glide(f, 0, 22);
  const land = usePop(f, 10);
  const fade = progress(f, 22, 5);
  const angle = (1-fold) * 115;
  return <div style={{position:"relative", width:180, height:180,
    transform: `translate(${-455*(1-fold)}px, ${135*(1-fold)}px) rotate(${(fold-1)*14}deg) scale(${2.1-1.1*land})`}}>
    <div style={{position:"absolute", inset:0, opacity:1-fade}}>
      <svg viewBox="0 0 64 64" width="180" height="180" style={{overflow:"visible"}}>
        <g style={{transformOrigin:"35px 30px", transform:`perspective(130px) rotateX(${angle}deg) rotateZ(${angle*.28}deg)`}}>
          <path fill="#0bbd9c" d="M7 14L40 25L35 36Z"/>
          <path fill="#056c66" d="M7 14L39 30L33 33Z"/>
        </g>
        <path fill="#49d1d1" style={{transformOrigin:"34px 32px",transform:`perspective(130px) rotateX(${-angle}deg)`}} d="M9 47L34 30L41 35Z"/>
        <path fill={ink} d="M15 55L34 34L39.5 26.5Q43 20 50 20H58L52 24L47 34Q46 36 43 38Z"/>
      </svg>
    </div>
    <Img src={staticFile("swift.svg")} style={{width:180, position:"absolute", inset:0, opacity:progress(f,11,12)}}/>
  </div>;
}

export function Finish({lang}: Props) {
  const f = useCurrentFrame();
  const text = usePop(f, 11);
  const sub = progress(f, 20, 18);
  return <AbsoluteFill>
    <Panorama/>
    <AbsoluteFill style={{alignItems:"center", top:111, color:ink}}>
      <Swift frame={f}/>
      <div style={{marginTop:20, opacity:text, transform:`translateY(${50*(1-text)}px)`, fontWeight:700, lineHeight:1.28, letterSpacing:-3, fontSize:121}}>
        {copy[lang].name}
      </div>
      <div style={{marginTop:22, fontSize:44, fontWeight:600, opacity:sub, transform:`translateY(${24*(1-sub)}px)`}}>
        {copy[lang].outro}
      </div>
      <div style={{marginTop:23, color:teal, font:"700 38px Segoe UI", opacity:sub}}>jeffguo7.github.io/Snapling</div>
    </AbsoluteFill>
  </AbsoluteFill>;
}
