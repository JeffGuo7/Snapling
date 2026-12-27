"""Build the standalone Snapling Pages site using only the Python standard library."""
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
ORIGIN = "https://snapling.net/"
PLUGINS = "https://plugins.snapling.net/"
INSTALLER = f"{GITHUB}/releases/download/v0.8.0/Snapling-Setup-x64.exe"
DIGEST = "189c11f3aba7508c0509195dbde81b794e5c1cb3ff161bb82cbc7ade57adf47f"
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
    mode = {"lan-transfer": "network", "steps": "local", "prompt": "online"}[item["mode"]]
    note = (f'<small class="required">{words["transferVersion"]}</small>' if mode == "network"
            else f'<small>{words[mode]}</small>')
    terms = " ".join([ident, *item["aliases"], *item["names"].values(), words[mode]])
    return (f'<li data-words="{text(terms)}"><a href="{catalog}#id={ident}">'
            f'<img width="37" height="37" loading="lazy" alt="" src="{base}assets/{glyph}.svg">'
            f'<span>{text(item["names"][lang])}</span>{note}'
            f'{icon("external")}</a></li>')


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
    return template.substitute(
        **data, origin=ORIGIN, canonical=f"{ORIGIN}{lang}/", icons=symbols,
        lang=lang, tag=tag, fromTag=from_tag, languageName=label, base=base, github=GITHUB,
        auto='<script src="./locale.js"></script>' if home else "",
        wordmark='<span>Snapling</span>' if lang == "zh" else "",
        alternate="\n  ".join(
            [f'<link rel="alternate" hreflang="{l}" href="{ORIGIN}{k}/">' for k, (l, _) in LANGS.items()]
            + [f'<link rel="alternate" hreflang="x-default" href="{ORIGIN}">']),
        languages="".join(f'<a lang="{l}" href="{base}{k}/"'
                          + (' aria-current="page"' if k == lang else '') + f'>{name}</a>'
                          for k, (l, name) in LANGS.items()),
        installer=INSTALLER, checksum=DIGEST, plugins=catalog,
        docsURL=f"{GITHUB}/blob/main/README{'' if lang == 'zh' else '.' + lang}.md",
        buildURL=f"{GITHUB}/blob/main/CONTRIBUTING.md" + ("" if lang == "zh" else "#english"),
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


def build():
    # Never expose the workspace, the film renderer or a local installation to Pages.
    entries = "".join(f"  <url><loc>{ORIGIN}{code}/</loc></url>\n" for code in LANGS)
    files = {
        "index.html": page("zh", home=True),
        "robots.txt": f"User-agent: *\nAllow: /\nSitemap: {ORIGIN}sitemap.xml\n",
        "sitemap.xml": ('<?xml version="1.0" encoding="UTF-8"?>\n'
                        '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
                        f'{entries}</urlset>\n'),
        ".nojekyll": "",
        "LICENSE.txt": ROOT / "LICENSE",
        "site.js": SITE / "site.js", "locale.js": SITE / "locale.js", "site.css": SITE / "site.css",
        "assets/railway.webp": SITE / "assets/railway.webp",
        "assets/swift.svg": ROOT / "assets/swift.svg",
        "assets/translate.svg": ROOT / "assets/translate.svg",
    }
    for lang in LANGS:
        files[f"{lang}/index.html"] = page(lang)
        for movie in (f"{lang}.mp4", f"{lang}-lite.mp4"):
            files[f"media/{movie}"] = SITE / "media" / movie
        files[f"media/poster-{lang}.webp"] = ROOT / "previews" / f"poster-{lang}.webp"
        for name in [f"{lang}.woff2", f"OFL-{lang}.txt"]:
            files[f"assets/{name}"] = SITE / "assets" / name
    for item in read("plugins"):
        path = f'assets/{item["icon"]}.svg'
        files[path] = SITE / path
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
