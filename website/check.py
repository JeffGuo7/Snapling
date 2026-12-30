"""Check all published pages and the README media without a JS dependency tree."""
import argparse
import base64
import hashlib
import json
import re
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import urljoin, urlsplit
from xml.etree import ElementTree

ROOT = Path(__file__).resolve().parents[1]
SITE = ROOT / "target" / "website"
ORIGIN = "https://snapling.net/"
RELEASE = json.loads((SITE / "release.json").read_text(encoding="utf8"))
VERSION = RELEASE["version"]
ASSET = "Snapling-Setup-x64.exe"
RELEASES = "https://github.com/JeffGuo7/Snapling/releases"
DOWNLOAD = f"{RELEASES}/download/v{VERSION}/{ASSET}"
NOTES = f"{RELEASES}/tag/v{VERSION}"


class Page(HTMLParser):
    def __init__(self, file):
        super().__init__()
        self.ids = set()
        self.urls = set()
        self.installer = []
        self.canonical = []
        self.feed(file.read_text(encoding="utf8"))

    def handle_starttag(self, tag, attrs):
        data = dict(attrs)
        if tag == "link" and data.get("rel") == "canonical":
            self.canonical.append(data["href"])
        if "id" in data:
            assert data["id"] not in self.ids, data["id"]
            self.ids.add(data["id"])
        for key in ("src", "srcset", "href", "data-poster", "data-lite"):
            if key in data:
                href = data[key]
                self.urls.add(href)
                if href.endswith(".exe"):
                    self.installer.append(href)
        if tag == "video":
            assert data.get("preload") == "none" and "src" not in data


def animation(file):
    data = file.read_bytes()
    assert data[:4] == b"RIFF" and data[8:12] == b"WEBP"
    pos = 12
    frames = duration = 0
    while pos + 8 <= len(data):
        size = int.from_bytes(data[pos + 4:pos + 8], "little")
        if data[pos:pos + 4] == b"ANMF":
            frames += 1
            duration += int.from_bytes(data[pos + 20:pos + 23], "little")
        pos += 8 + size + size % 2
    assert pos == len(data) and frames > 100 and abs(duration - 22000) <= 100, file
    assert len(data) <= 2_500_000, file


def check(lang):
    folder = SITE / lang
    page = Page(folder / "index.html")
    assert page.canonical == [f"{ORIGIN}{lang}/"]
    assert {"film", "player", "versions", "plugins", "capture", "card", "film-quality", "film-retry"} <= page.ids
    assert page.installer == [DOWNLOAD, DOWNLOAD]
    for info in RELEASE["platforms"].values():
        for item in info["files"].values():
            href = DOWNLOAD.rsplit("/", 1)[0] + "/" + item["name"]
            assert {href, href+".sha256"} <= page.urls
    assert {NOTES, DOWNLOAD + ".sha256"} <= page.urls
    html = (folder / "index.html").read_text(encoding="utf8")
    assert f'<code id="checksum">{RELEASE["sha256"]}</code>' in html
    assert f'Windows x64 · v{VERSION} · {RELEASE["bytes"] / 2**20:.1f} MiB' in html
    assert re.search(r'<p class="version"><span id="desktop-version">[^<]*' + re.escape(VERSION), html)
    assert {"install-help", "contact", "email", "copy-email", "email-status"} <= page.ids
    assert "#contact" in page.urls and "https://github.com/JeffGuo7/Snapling/issues/new/choose" in page.urls
    email = re.search(r'id="email" href="(mailto:([^?"]+)\?subject=Snapling)" dir="ltr">([^<]+)</a>', html)
    assert email and email[2] == email[3] and re.fullmatch(r"[a-zA-Z0-9.+_-]+@[a-zA-Z0-9.-]+", email[2])
    for href in page.urls:
        if href == email[1]:
            continue
        if href.startswith("#"):
            assert href[1:] in page.ids, href
        url = urlsplit(urljoin(folder.as_uri() + "/", href))
        if url.scheme == "file":
            target = (folder / urlsplit(href).path).resolve()
            assert target.is_relative_to(SITE) and target.exists(), (lang, href)
        else:
            assert url.scheme == "https" and url.netloc in {"github.com", "snapling.net", "plugins.snapling.net"}, href
    for other in ("zh", "en", "ja", "ko"):
        assert f"../{other}/" in page.urls
    limit = 8_000_000
    for movie in (f"{lang}.mp4", f"{lang}-lite.mp4"):
        assert f"../media/{movie}" in page.urls
        mp4 = (SITE / "media" / movie).read_bytes()
        assert 0 < mp4.find(b"moov") < mp4.find(b"mdat") and len(mp4) < limit
        assert b"avc1" in mp4 and b"mp4a" in mp4
        limit = len(mp4)  # The low-bandwidth stream must be smaller.
    filename = "README.md" if lang == "zh" else f"README.{lang}.md"
    readme = (ROOT / filename).read_text(encoding="utf8")
    assert NOTES in readme and DOWNLOAD + ".sha256" in readme, filename
    assert f'{ORIGIN}{lang}/#film' in readme and f'{ORIGIN}media/{lang}.mp4' in readme
    assert f'src="previews/film-{lang}.webp"' in readme
    assert f'srcset="previews/poster-{lang}.webp"' in readme
    animation(ROOT / "previews" / f"film-{lang}.webp")
    data = json.loads((ROOT / "website/content" / f"{lang}.json").read_text(encoding="utf8"))
    assert len(data["faq"]) >= 4 and len(data["sentences"]) == 4


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--installer", type=Path, help="Verify the exact EXE and its sibling .sha256 file")
    exe = parser.parse_args().installer
    assert (SITE / "release.json").read_bytes() == (ROOT / "website/release.json").read_bytes()
    if exe is not None:
        assert exe.name == ASSET and exe.stat().st_size == RELEASE["bytes"]
        with exe.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        assert digest == RELEASE["sha256"]
        assert exe.with_suffix(".exe.sha256").read_bytes() == f"{digest}  {ASSET}\n".encode()
        print(f"Verified {ASSET} v{VERSION} and SHA-256 {digest}")
    home = (SITE / "index.html").read_text(encoding="utf8")
    script = (SITE / "locale.js").read_text(encoding="utf8").strip()
    digest = base64.b64encode(hashlib.sha256(script.encode()).digest()).decode()
    assert f"<script>{script}</script>" in home and f"'sha256-{digest}'" in home
    assert "unsafe-inline" not in home and 'src="./locale.js"' not in home
    for size, budget in (("small", 45_000), ("wide", 115_000)):
        artwork = SITE / "assets" / f"railway-{size}.webp"
        assert artwork.stat().st_size <= budget and artwork.read_bytes()[8:12] == b"WEBP"
    codes = ("zh", "en", "ja", "ko")
    assert f"Sitemap: {ORIGIN}sitemap.xml" in (SITE / "robots.txt").read_text(encoding="utf8").splitlines()
    urls = ElementTree.parse(SITE / "sitemap.xml").findall("{*}url/{*}loc")
    assert sorted(node.text for node in urls) == sorted(f"{ORIGIN}{code}/{suffix}" for code in codes for suffix in ("", "privacy/"))
    for code in codes:
        check(code)
        assert f"../{code}/privacy/" in Page(SITE / code / "index.html").urls
        file = SITE / code / "privacy/index.html"
        policy = Page(file)
        assert policy.canonical == [f"{ORIGIN}{code}/privacy/"]
        assert all(f"../../{key}/privacy/" in policy.urls for key in codes)
        html = file.read_text(encoding="utf8")
        assert "<script" not in html and html.count("<section>") == 9 and "MCP" in html
        assert "GitHub" in html
        landing = (SITE / code / "index.html").read_text(encoding="utf8")
        assert "#id=studio.voiceover" in landing and "CC BY-NC" in landing and "WAV" in landing
        assert "mailto:guojeff7@gmail.com" in html and "Microsoft Store" in html
    print("All localized pages, internal links, MP4 containers and animated README previews passed.")
