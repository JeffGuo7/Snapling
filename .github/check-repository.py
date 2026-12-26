"""Check the repository landing pages and desktop version stamps."""
import re
import tomllib
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
errors = []


def read(name):
    return (ROOT / name).read_text(encoding="utf-8-sig")


PAGES = {"README.md", "README.en.md", "README.ja.md", "README.ko.md"}


def check_page(name):
    page = read(name)
    links = set(re.findall(r'\]\(([^)\s]+)\)|(?:href|src)="([^"]+)"', page))
    targets = {md or html for md, html in links}
    required = set()
    if name in PAGES:
        required = PAGES.difference({name}) | {
            "LICENSE",
            "https://github.com/JeffGuo7/Snapling/releases/latest/download/Snapling-Setup-x64.exe",
        }
        if name in {"README.md", "README.en.md"}:
            required.add("previews/screenshot-translation.png")
        if not any(p.startswith("https://jeffguo7.github.io/Snapling-Plugins/?lang=") for p in targets):
            errors.append(f"{name}: missing localized catalog link")
    for link in sorted(required - targets):
        errors.append(f"{name}: missing {link}")
    for link in targets:
        url = urlsplit(link)
        if url.scheme or url.netloc or not url.path:
            continue
        path = ((ROOT / name).parent / unquote(url.path)).resolve()
        if not path.is_relative_to(ROOT) or not path.exists():
            errors.append(f"{name}: broken local link {link}")


for name in sorted(PAGES | {"CHANGELOG.md", "CONTRIBUTING.md", "docs/国际化.md", "docs/模型接入.md",
                            "docs/轻划插件.md", "docs/跨平台架构.md", "skills/snapling-plugin/SKILL.md"}):
    check_page(name)

# User-facing setup strings must be available in every supported locale.
installer = read("installer/setup.nsi")
locales = {"ENGLISH", "SIMPCHINESE", "JAPANESE", "KOREAN"}
labels = re.findall(r'LangString (\w+) \x24\{LANG_(\w+)\} "([^"\r\n]+)"', read("installer/languages.nsh"))
used = set(re.findall(r'\x24\((\w+)\)', installer))
for key in used:
    values = [lang for label, lang, text in labels if label == key and text.strip()]
    if set(values) != locales or len(values) != len(locales):
        errors.append(f"Missing or duplicate translations for {key}")
if not used or used != {label for label, _, _ in labels}:
    errors.append("Unexpected setup strings")

version = tomllib.loads(read("Cargo.toml"))["package"]["version"]
numeric = version.replace(".", ",") + ",0"
stamps = {
    "assets/provider.rc": [f"{key} {numeric}" for key in ("FILEVERSION", "PRODUCTVERSION")]
    + [f'"{key}", "{version}"' for key in ("FileVersion", "ProductVersion")],
    "installer/setup.nsi": [f'!define VERSION "{version}"'],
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
print(f"Four READMEs, developer guides, {len(labels)} setup labels and application version {version} checked.")
