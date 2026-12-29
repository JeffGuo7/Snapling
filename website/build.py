"""Build the standalone Snapling Pages site using only the Python standard library."""
import base64
import hashlib
import json
import re
import shutil
from html import escape
from pathlib import Path
from string import Template

SITE = Path(__file__).resolve().parent
ROOT = SITE.parent
OUTPUT = ROOT / "target" / "website"
GITHUB = "https://github.com/JeffGuo7/Snapling"
CONTACT = "guojeff7@gmail.com"
ORIGIN = "https://snapling.net/"
PLUGINS = "https://plugins.snapling.net/"
RELEASE = json.loads((SITE / "release.json").read_text(encoding="utf-8"))
VERSION = RELEASE["version"]
if not (re.fullmatch(r"\d+\.\d+\.\d+", VERSION) and re.fullmatch(r"[a-f0-9]{64}", RELEASE["sha256"])
        and isinstance(RELEASE["bytes"], int) and RELEASE["bytes"] > 0):
    raise ValueError("Invalid Windows release metadata")
SIZE = f'{RELEASE["bytes"] / 2**20:.1f} MiB'
INSTALLER = f"{GITHUB}/releases/download/v{VERSION}/Snapling-Setup-x64.exe"
LANGS = {"zh": ("zh-CN", "简体中文"), "en": ("en-US", "English"),
         "ja": ("ja-JP", "日本語"), "ko": ("ko-KR", "한국어")}


def read(name):
    return json.loads((SITE / "content" / f"{name}.json").read_text(encoding="utf-8"))


def text(value):
    if not isinstance(value, str) or not value.strip():
        raise ValueError(f"Missing translation: {value!r}")
    return escape(value)


def icon(name):
    return f'<svg aria-hidden="true" class="i-{name}"><use href="#{name}"/></svg>'


def ticket(rows, tag, target=False):
    side = "translated" if target else "original"
    hidden = 'true' if target else 'false'
    cells = "".join(f"<span>{text(label)} <b>{v}</b></span>"
                    for label, v in zip(rows[1:], ["18:30", "02", "08A"], strict=True))
    return (f'<span class="side {side}" lang="{tag}" aria-hidden="{hidden}">'
            f'<strong>{text(rows[0])}</strong><span class="info">{cells}</span></span>')


def feature(item, lang, base, catalog, words):
    ident = item["id"]
    glyph = item["icon"]
    if not re.fullmatch(r"[a-z0-9-]+\.[a-z0-9-]+", ident) or not re.fullmatch(r"[a-z-]+", glyph):
        raise ValueError(f"Invalid featured plugin: {ident}")
    mode = {"voiceover": "local", "inventory-check": "local", "lan-transfer": "network", "steps": "local", "prompt": "online"}[item["mode"]]
    required = {"voiceover": "voiceoverVersion", "inventory-check": "inventoryVersion", "lan-transfer": "transferVersion"}.get(item["mode"])
    note = (f'<small class="required">{text(words[required])}</small>' if required
            else f'<small>{text(words[mode])}</small>')
    terms = " ".join([ident, *item["aliases"], *item["names"].values(), words[mode]])
    return (f'<li data-words="{text(terms)}"><a href="{catalog}#id={ident}">'
            f'<img width="37" height="37" loading="lazy" alt="" src="{base}assets/{glyph}.svg">'
            f'<span>{text(item["names"][lang])}</span>{note}'
            f'{icon("external")}</a></li>')


def platform_downloads(words):
    releases = RELEASE["platforms"]
    def asset(key, kind, arch, label):
        info = releases[key]
        name = f"Snapling-{VERSION}-{arch}.{kind}"
        item = info["files"][kind]
        if (info["version"] != VERSION or item["name"] != name or
                not re.fullmatch("[a-f0-9]{64}", item["sha256"]) or item["bytes"] <= 0):
            raise ValueError(f"Invalid package {name}")
        url = f"{GITHUB}/releases/download/v{VERSION}/{name}"
        return (f'<div class="package"><a href="{url}">{label}</a>'
                f'<small>{item["bytes"] / 2**20:.1f} MiB</small>'
                f'<a class="sum" href="{url}.sha256" aria-label="{label} SHA-256">SHA-256</a></div>')

    mac = (asset("macos-aarch64", "dmg", "arm64", "Apple Silicon · DMG") +
           asset("macos-x86_64", "dmg", "amd64", "Intel · DMG"))
    linux = (asset("linux-x86_64", "deb", "amd64", "Debian / Ubuntu · DEB") +
             asset("linux-x86_64", "AppImage", "amd64", "AppImage · x86_64"))
    return "".join(f'<section class="packages" id="{key}"><h3>{name} <small>v{VERSION} · {words["previewLabel"]}</small></h3>'
                   f'<p>{words[key+"Hint"]}</p>{items}</section>'
                   for key, name, items in [("macos", "macOS", mac), ("linux", "Linux", linux)])


def guide_steps(steps):
    def keys(match):
        # Wrap the whole chord to prevent short orphaned lines on phones.
        return '<kbd>' + match[0] + '</kbd>'

    output = []
    for title, instructions in steps:
        sentence = re.sub(r"Ctrl \+ Alt \+ T|Alt \+ Q", keys, text(instructions))
        output.append(f'<li><strong>{text(title)}</strong><p>{sentence}</p></li>')
    return "".join(output)


def page(lang, *, home=False):
    base = "./" if home else "../"
    tag, label = LANGS[lang]
    source = "zh" if lang == "en" else "en"
    from_tag = LANGS[source][0]
    words = read(lang)
    if words.keys() != read("en").keys():
        raise ValueError(f"Incomplete page strings for {lang}")
    data = {key: text(value) for key, value in words.items() if isinstance(value, str)}
    for key in ("version", "release"):
        data[key] = data[key].format(version=VERSION)
    for key in ["hero", "picture", "tools"]:
        first, last = words[key]
        data[key] = f'{text(first)}<br><em>{text(last)}</em>'
    symbols = (SITE / "icons.svg").read_text(encoding="utf-8")
    data.update({name: icon(name) for name in re.findall(r'<symbol id="(\w+)"', symbols)})
    catalog = f"{PLUGINS}?lang={tag}"
    first, second = data.pop("pair").split(" → ")
    examples = list(zip(read(source)["sentences"], words["sentences"], strict=True))
    tickets = read("tickets")
    template = Template((SITE / "index.html").read_text(encoding="utf-8"))
    # Only the language redirect is synchronous. Hash the exact UTF-8 text
    # inserted below so the root does not need an extra round trip or unsafe-inline.
    locale = (SITE / "locale.js").read_text(encoding="utf-8").strip() if home else ""
    digest = base64.b64encode(hashlib.sha256(locale.encode()).digest()).decode()
    return template.substitute(
        **data, origin=ORIGIN, canonical=f"{ORIGIN}{lang}/", icons=symbols,
        lang=lang, tag=tag, fromTag=from_tag, languageName=label, base=base, github=GITHUB,
        auto=f"<script>{locale}</script>" if home else "",
        localeHash=f" 'sha256-{digest}'" if home else "", email=text(CONTACT),
        wordmark='<span>Snapling</span>' if lang == "zh" else "",
        alternate="\n  ".join(
            [f'<link rel="alternate" hreflang="{l}" href="{ORIGIN}{k}/">' for k, (l, _) in LANGS.items()]
            + [f'<link rel="alternate" hreflang="x-default" href="{ORIGIN}">']),
        languages="".join(f'<a lang="{l}" href="{base}{k}/"'
                          + (' aria-current="page"' if k == lang else '') + f'>{name}</a>'
                          for k, (l, name) in LANGS.items()),
        privacyLabel=text(read("privacy")[tag]["label"]),
        platformDownloads=platform_downloads(data),
        installer=INSTALLER, checksum=RELEASE["sha256"], plugins=catalog,
        startLead=f"Windows x64 · v{VERSION} · {SIZE}", releaseURL=f"{GITHUB}/releases/tag/v{VERSION}",
        docsURL=f"{GITHUB}/blob/main/README{'' if lang == 'zh' else '.' + lang}.md",
        legacyURL=f"{catalog}#v=0.8", first=first, second=second,
        guideSteps=guide_steps(words["steps"]),
        initial=text(examples[0][0]), translated=text(examples[0][1]),
        examples="".join(f'<span data-source="{text(s)}">{text(t)}</span>' for s, t in examples),
        sourceTicket=ticket(tickets[source], from_tag), targetTicket=ticket(tickets[lang], tag, True),
        featured="".join(feature(item, lang, base, catalog, data) for item in read("plugins")),
        faq="".join(f'<details><summary>{text(q)}{icon("plus")}</summary><p>{text(a)}</p></details>'
                    for q, a in words["faq"]),
        chapters="".join(f'<button data-time="{t}"><b>00:{t:02d}</b>{text(title)}</button>'
                         for t, title in zip([0, 6, 13], words["chapters"], strict=True)),
    )


def privacy(lang):
    tag = LANGS[lang][0]
    record = read("privacy")[tag]
    template = Template((SITE / "privacy.html").read_text(encoding="utf-8"))
    return template.substitute(
        tag=tag, title=text(record["title"]), date=text(record["date"]),
        intro=text(record["intro"]), contact=text(read(lang)["contact"]), email=CONTACT,
        canonical=f"{ORIGIN}{lang}/privacy/",
        alternate="\n  ".join(f'<link rel="alternate" hreflang="{code}" href="{ORIGIN}{key}/privacy/">'
                               for key, (code, _) in LANGS.items()),
        languages="".join(f'<a lang="{code}" href="../../{key}/privacy/"'
                          + (' aria-current="page"' if key == lang else '') + f'>{name}</a>'
                          for key, (code, name) in LANGS.items()),
        sections="".join(f'<section><h2>{text(h)}</h2><p>{text(p)}</p></section>'
                         for h, p in record["sections"]),
    )


def build():
    # Never expose the workspace, the film renderer or a local installation to Pages.
    entries = "".join(f"  <url><loc>{ORIGIN}{code}/</loc></url>\n" for code in LANGS)
    entries += "".join(f"  <url><loc>{ORIGIN}{code}/privacy/</loc></url>\n" for code in LANGS)
    files = {
        "privacy.css": SITE / "privacy.css",
        "index.html": page("zh", home=True),
        "release.json": SITE / "release.json",
        "robots.txt": f"User-agent: *\nAllow: /\nSitemap: {ORIGIN}sitemap.xml\n",
        "sitemap.xml": ('<?xml version="1.0" encoding="UTF-8"?>\n'
                        '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
                        f'{entries}</urlset>\n'),
        ".nojekyll": "",
        "LICENSE.txt": ROOT / "LICENSE",
        "site.js": SITE / "site.js", "locale.js": SITE / "locale.js", "site.css": SITE / "site.css",
        "assets/railway-small.webp": SITE / "assets/railway-small.webp",
        "assets/railway-wide.webp": SITE / "assets/railway-wide.webp",
        "assets/railway.webp": SITE / "assets/railway.webp",
        "assets/swift.svg": ROOT / "assets/swift.svg",
        "assets/translate.svg": ROOT / "assets/translate.svg",
    }
    for lang in LANGS:
        files[f"{lang}/index.html"] = page(lang)
        files[f"{lang}/privacy/index.html"] = privacy(lang)
        for movie in (f"{lang}.mp4", f"{lang}-lite.mp4"):
            files[f"media/{movie}"] = SITE / "media" / movie
        files[f"media/poster-{lang}.webp"] = ROOT / "previews" / f"poster-{lang}.webp"
        for name in [f"{lang}.woff2", f"OFL-{lang}.txt"]:
            files[f"assets/{name}"] = SITE / "assets" / name
    for item in read("plugins"):
        path = f'assets/{item["icon"]}.svg'
        files[path] = ROOT / "assets/plugins/voiceover.svg" if item["icon"] == "voiceover" else SITE / path
    for name, source in files.items():
        dest = OUTPUT / name
        if not dest.resolve().is_relative_to(OUTPUT) or (isinstance(source, Path) and source.is_symlink()):
            raise ValueError(f"Unexpected output path for {name}")
        dest.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(source, Path):
            if source.suffix == ".svg":
                dest.write_bytes(source.read_bytes().replace(b"\r\n", b"\n"))
            else:
                shutil.copyfile(source, dest)
        else:
            dest.write_bytes(source.encode())
    unexpected = {p.relative_to(OUTPUT).as_posix() for p in OUTPUT.rglob("*") if p.is_file()} - files.keys()
    if unexpected:
        raise ValueError(f"Unexpected files in {OUTPUT}: {sorted(unexpected)}")
    print(f"Built {len(files)} files for {len(LANGS)} locales in {OUTPUT}")


if __name__ == "__main__":
    build()
