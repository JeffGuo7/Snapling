import {spawnSync} from "node:child_process";
import {mkdirSync} from "node:fs";
import {resolve} from "node:path";
import "./prepare.mjs";

const languages = ["zh", "en", "ja", "ko"];
const args = process.argv.slice(2);
const selected = args.filter(x => x !== "--reuse");
const skipRender = args.includes("--reuse");

function run(command, flags, env = {}) {
  const r = spawnSync(command, flags, {
    stdio: "inherit",
    env: {...process.env, ...env},
    windowsHide: true,
  });
  if (r.error) throw r.error;
  if (r.status !== 0) throw new Error(`${command} failed (${r.status})`);
}

mkdirSync("../website/media", {recursive: true});
for (const locale of selected.length ? selected : languages) {
  if (!languages.includes(locale)) throw new Error("Choose zh, en, ja or ko");
  const master = `out/${locale}-master.mp4`;
  const work = resolve("out", `temp-${locale}`);
  mkdirSync(work, {recursive: true});
  if (!skipRender) {
    run(process.execPath, [
      "node_modules/@remotion/cli/remotion-cli.js", "render", "src/index.ts", `Snapling-${locale}`, master,
      "--codec=h264", "--crf=17", "--image-format=png", "--pixel-format=yuv420p",
      "--concurrency=5", "--audio-bitrate=192k", "--overwrite",
    ], {TEMP:work, TMP:work});
  }
  const transcode = (...params) => run("ffmpeg", [
    "-v", "error", "-nostdin", "-y", "-i", master, "-map_metadata", "-1", ...params,
  ]);
  // Start each clickable chapter at a sync frame, including the 6 s transition.
  transcode("-c:v", "libx264", "-preset", "slow", "-threads", "6", "-crf", "23",
    "-pix_fmt", "yuv420p", "-force_key_frames", "0,6,13", "-c:a", "copy",
    "-movflags", "+faststart", `../website/media/${locale}.mp4`);
  transcode("-c:v", "libx264", "-preset", "slow", "-threads", "6", "-crf", "26",
    "-pix_fmt", "yuv420p", "-force_key_frames", "0,6,13", "-vf", "scale=960:540:flags=lanczos",
    "-c:a", "aac", "-b:a", "96k", "-movflags", "+faststart", `../website/media/${locale}-lite.mp4`);
  transcode("-an", "-ss", "3.5", "-vf", "scale=1280:720:flags=lanczos",
    "-frames:v", "1", "-c:v", "libwebp", "-quality", "90", `../previews/poster-${locale}.webp`);
  transcode("-an", "-vf", "fps=15,scale=864:486:flags=lanczos", "-c:v", "libwebp_anim",
    "-pix_fmt", "yuv420p", "-compression_level", "5", "-quality", "82", "-loop", "0",
    `../previews/film-${locale}.webp`);
  console.log(`Wrote both MP4s, poster and animated README for ${locale}`);
}
