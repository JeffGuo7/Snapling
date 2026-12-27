import {AbsoluteFill, Img, staticFile, useCurrentFrame} from "remotion";
import {copy, Props} from "./copy";
import {Brand, glide, ink, Keys, Message, mint, progress, teal} from "./parts";
import tickets from "../../website/content/tickets.json";

function Ticket({lang}: Props) {
  const words = tickets[lang];
  return <AbsoluteFill style={{borderRadius: 36, overflow: "hidden", background: "#fffefa", color: ink}}>
    <Img src={staticFile("railway.webp")} style={{width: "100%", height: 420, objectFit: "cover", objectPosition: "50% 68%"}}/>
    <div style={{position: "absolute", top: 48, left: 52, fontWeight: 700, fontSize: 68, letterSpacing: -2}}>
      {words[0]}
    </div>
    <div style={{display: "grid", gridTemplateColumns: "1.15fr 1fr .7fr", padding: "37px 60px",
      fontWeight: 600, fontSize: 38, color: "#376166"}}>
      {["18:30","02","08A"].map((v,i) => <div key={v} style={{
        borderLeft: i ? "3px dashed #a1cabe" : undefined, paddingLeft: i ? 62 : 0}}>
        <div style={{height: 55}}>{words[i + 1]}</div>
        <div style={{font: "700 78px/1.2 Segoe UI", color: i ? ink : teal}}>{v}</div>
      </div>)}
    </div>
    {["left","right"].map(side => <div key={side} style={{position: "absolute", [side]: -24, top:396, width:48, height:48, borderRadius:"50%", background:ink}}/>)}
  </AbsoluteFill>;
}

export function Capture({lang}: Props) {
  const f = useCurrentFrame();
  const drag = glide(f, 31, 43);
  const prompt = glide(f, 74, 10);
  const scan = glide(f, 107, 22);
  const border = progress(f, 24, 7) - progress(f, 117, 12);
  const fullW = 1156, fullH = 726;
  const rectW = fullW*drag, rectH = fullH*drag;
  return <AbsoluteFill style={{background: ink}}>
    <svg width="1920" height="1080" style={{position: "absolute", opacity:.18}} fill="none" stroke="#81cabe" strokeWidth="2">
      {Array.from({length: 16}, (_,i) => (
        <path key={i} d={`M -100 ${920 + i*21} C 460 ${1110 + i*7}, 1080 ${960 - i*4}, 1460 ${290 - i*21} S 2010 ${150 - i*40} 2200 -90`}/>
      ))}
    </svg>
    <Brand dark/>
    {prompt < 1 && <Message dark lines={copy[lang].capture} enter={progress(f,1,16) * (1 - prompt)}>
      <Keys dark keys={["Ctrl","Alt","S"]}/>
    </Message>}
    {prompt > 0 && <Message dark lines={copy[lang].translate} enter={prompt}>
      <Keys dark keys={["T"]}/>
    </Message>}
    <div style={{position:"absolute", left:715, top:177, width: fullW, height: fullH}}>
      <div style={{position: "absolute", left:38, top:38, width:1080, height:650,
        boxShadow:"0 50px 100px #0004", borderRadius:36}}>
        <Ticket lang={lang === "en" ? "zh" : "en"}/>
        <AbsoluteFill style={{clipPath: `inset(0 ${100 - 100*scan}% 0 0)`}}>
          <Ticket lang={lang}/>
        </AbsoluteFill>
        {scan > 0 && scan < 1 && <div style={{position: "absolute", left: `${scan*100}%`, top:0,
          height:"100%", width:6, background:mint, boxShadow:"0 0 60px 18px #28d5bb88"}}/>}
      </div>
      <div style={{opacity:border}}>
        <div style={{position:"absolute", inset:0, background:"#001e2780", borderRadius:36,
          clipPath: `polygon(${rectW}px 0,100% 0,100% 100%,0 100%,0 ${rectH}px,${rectW}px ${rectH}px)`}}/>
        {drag > 0 && <div style={{position:"absolute", width:rectW, height:rectH, outline:`4px solid ${mint}`}}>
          {[[0,0],[0,1],[1,0],[1,1]].map(([x,y]) => <div key={x*2+y} style={{position:"absolute", top:rectH*y - 9, left:rectW*x - 9, width:18, height:18, background:mint, borderRadius:3}}/>)}
        </div>}
        <svg width="68" height="68" style={{position:"absolute", left:rectW-34, top:rectH-34}}>
          <path d="M0 34h68M34 0v68" stroke={ink} strokeWidth="8"/>
          <path d="M0 34h68M34 0v68" stroke="white" strokeWidth="4"/>
        </svg>
      </div>
    </div>
  </AbsoluteFill>;
}
