"""Check both repository landing pages and desktop version stamps offline."""
import re
import tomllib
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
errors = []


def read(name):
    return (ROOT / name).read_text(encoding="utf-8-sig")


def check_page(name, alternate):
    page = read(name)
    links = set(re.findall(r'\]\(([^)\s]+)\)|(?:href|src)="([^"]+)"', page))
    targets = {md or html for md, html in links}
    required = {
        alternate,
        "LICENSE",
        "https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Setup-x64.exe",
        "https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Offline-x64.exe",
        "previews/screenshot-translation.png",
    }
    for link in sorted(required - targets):
        errors.append(f"{name}: missing {link}")
    for link in targets:
        url = urlsplit(link)
        if url.scheme or url.netloc or not url.path:
            continue
        path = (ROOT / unquote(url.path)).resolve()
        if not path.is_relative_to(ROOT) or not path.exists():
            errors.append(f"{name}: broken local link {link}")


check_page("README.md", "README.en.md")
check_page("README.en.md", "README.md")

version = tomllib.loads(read("Cargo.toml"))["package"]["version"]
numeric = version.replace(".", ",") + ",0"
stamps = {
    "assets/provider.rc": [f"{key} {numeric}" for key in ("FILEVERSION", "PRODUCTVERSION")]
    + [f'"{key}", "{version}"' for key in ("FileVersion", "ProductVersion")],
    "installer/setup.nsi": [f'!define VERSION "{version}"'],
    "installer/offline.nsi": [
        f'VIProductVersion "{version}.0"',
        f'"ProductVersion" "{version}"',
        f'"FileVersion" "{version}"',
    ],
    "kernel/translate.mjs": [f"'Snapling/{version}'"],
    "portable/使用说明.txt": [f"轻划  {version}  |"],
}
for name, expected in stamps.items():
    data = read(name)
    for stamp in expected:
        if stamp not in data:
            errors.append(f"{name}: expected {stamp}")

if errors:
    raise SystemExit("\n".join(errors))
print(f"Both READMEs and application version {version} checked.")
