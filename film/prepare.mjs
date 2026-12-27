// Stage only the public assets needed by the renderer.
import {copyFileSync, mkdirSync} from "node:fs";
import {fileURLToPath} from "node:url";

process.chdir(fileURLToPath(new URL(".", import.meta.url)));
mkdirSync("public", {recursive: true});
function stage(path, name = path.split("/").pop()) {
  copyFileSync(path, `public/${name}`);
}
stage("../assets/swift.svg");
stage("../website/assets/railway.webp");
stage("media/flight.m4a");
for (const lang of ["zh", "en", "ja", "ko"]) {
  const zh = lang === "zh";
  const preview = (type) => `../previews/${type}${zh ? "" : "-" + lang}.png`;
  const capture = (type) => `media/${type}-${lang}.png`;
  stage(preview(zh ? "translation-card" : "reading"), `reading-${lang}.png`);
  stage(preview(zh ? "launcher" : "home"), `home-${lang}.png`);
  stage(zh || lang === "en" ? preview("plugins") : capture("plugins"), `plugins-${lang}.png`);
  stage(capture("imported"));
  stage(zh ? preview("lan") : capture("transfer"), `transfer-${lang}.png`);
}
