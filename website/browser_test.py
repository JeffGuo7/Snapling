"""Check the desktop and mobile site with an installed Chrome or Edge and Playwright."""
import argparse
from contextlib import nullcontext
from pathlib import Path
from runpy import run_path
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright

serve = run_path(str(Path(__file__).with_name("preview.py")))["serve"]
ORIGIN = "https://jeffguo7.github.io/Snapling/"
LANGS = {"zh": "zh-CN", "en": "en-US", "ja": "ja-JP", "ko": "ko-KR"}


def movie(page, direct):
    player, video = page.locator("#player"), page.locator("video")
    if not direct:
        page.locator("#film").click()
    expect(player).to_be_visible()
    assert page.url.endswith("/#film")
    assert video.evaluate("""v => new Promise(resolve => {
        if (v.readyState >= 1) return resolve(true);
        v.onloadedmetadata = () => resolve(true);
        v.onerror = () => resolve(false);
        setTimeout(() => resolve(false), 20000);
    })"""), f"Movie did not load on {page.url}"
    w, h, duration = video.evaluate("v => [v.videoWidth, v.videoHeight, v.duration]")
    assert w == 1920 and h == 1080 and abs(duration - 22) < .1, (w, h, duration)
    at = 13 if direct else 6
    page.locator(f'button[data-time="{at}"]').click()
    ok = video.evaluate("""(v, at) => new Promise(resolve => {
        const playing = () => {
            if (!v.paused && !v.seeking && v.currentTime > at && v.currentTime < at + 3) {
                v.removeEventListener("timeupdate", playing);
                resolve(true);
            }
        };
        playing();
        v.addEventListener("timeupdate", playing);
        setTimeout(() => resolve(false), 15000);
    })""", at)
    assert ok, f"Chapter {at} did not play on {page.url}"
    page.keyboard.press("Escape")
    expect(player).to_be_hidden()
    expect(page.locator("#film")).to_be_focused()
    expect(video).to_have_js_property("paused", True)
    assert video.evaluate("v => v.paused && !v.hasAttribute('src')")
    if not direct:
        page.go_forward()
        expect(player).to_be_visible()
        page.locator("#stop").click()
        expect(player).to_be_hidden()


def gestures(page):
    phrase = page.locator("#phrase")
    answer = page.locator("#answer")
    initial = answer.inner_text()
    phrase.click(button="middle")
    expect(answer).to_have_text(initial)
    page.locator("#dismiss").click()
    expect(page.locator("#card")).to_be_hidden()
    phrase.click(button="middle")
    expect(answer).to_have_text(initial)
    expect(answer).to_be_visible()
    phrase.press("Enter")
    expect(answer).to_have_text(initial)
    page.locator("#again").click()
    expect(answer).not_to_have_text(initial)
    page.locator("#copy").click()
    expect(page.locator("#copy")).to_have_class("done")
    assert page.evaluate("window.testCopy") == answer.inner_text()
    for _ in range(4):
        page.locator("#larger").click()
    expect(page.locator("#larger")).to_be_disabled()
    expect(page.locator("#size")).to_have_text("26")
    page.locator("#smaller").click()
    page.locator("#reset").click()
    expect(page.locator("#size")).to_have_text("18")
    ticket = page.locator("#ticket .translated")
    expect(ticket).to_be_hidden()
    page.locator("#swap").click()
    expect(ticket).to_be_visible()
    page.keyboard.press("t")
    expect(ticket).to_be_hidden()
    page.locator("#ticket").click()
    expect(ticket).to_be_visible()
    query = page.locator("#query")
    query.fill(" LAN ")
    row = page.locator("#featured li:visible a")
    expect(row).to_have_count(1)
    assert row.get_attribute("href").endswith("#id=studio.lan-transfer")
    query.press("ArrowDown")
    expect(row).to_be_focused()
    page.keyboard.press("Escape")
    expect(query).to_be_focused()
    query.fill("nothing-matches-this")
    expect(page.locator("#empty")).to_be_visible()
    page.locator("#clear").click()
    expect(row).to_have_count(4)
    page.locator(".questions summary").first.click()
    expect(page.locator(".questions details p").first).to_be_visible()


def check(browser, base, code, language):
    issues = []
    ctx = browser.new_context(locale=language, reduced_motion="reduce", viewport={"width": 1440, "height": 900})
    # Intercept the write in the isolated test page. Do not touch the user's clipboard.
    ctx.add_init_script("""Object.defineProperty(navigator, "clipboard", {
        value: {writeText: async text => { window.testCopy = text; }}
    });""")
    page = ctx.new_page()
    page.on("pageerror", lambda error: issues.append(str(error)))
    requests = []
    page.on("request", lambda req: requests.append(req.url))
    page.on("response", lambda res: issues.append(f"{res.status} {res.url}") if res.status >= 400 else None)
    page.goto(base + code + "/")
    expect(page.locator("html")).to_have_attribute("lang", language)
    page.evaluate("document.fonts.ready")
    for width in (320, 360, 390, 768, 821, 955, 1024, 1280, 1440):
        page.set_viewport_size({"width": width, "height": 840})
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), (code, width)
        assert page.locator("h1").evaluate("h => h.offsetHeight / parseFloat(getComputedStyle(h).lineHeight) < 2.2"), (code, width)
    gestures(page)
    assert not any(urlsplit(url).path.endswith(".mp4") for url in requests)
    assert all(url.startswith(base) for url in requests), requests
    movie(page, direct=False)
    page.set_viewport_size({"width": 390, "height": 844})
    page.goto(base + code + "/#film")
    movie(page, direct=True)
    page.locator("#language summary").click()
    expect(page.locator("#language a")).to_have_count(4)
    change_to = "ja" if code == "en" else "en"
    page.locator(f'#language a[lang="{LANGS[change_to]}"]').click()
    expect(page.locator("html")).to_have_attribute("lang", LANGS[change_to])
    page.goto(base)
    expect(page.locator("html")).to_have_attribute("lang", language)
    assert not issues, issues
    print(f"{language}: layout, gestures, privacy, language links, playback and seeking passed")
    ctx.close()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--channel", choices=["chrome", "msedge"], default="chrome")
    parser.add_argument("--live", action="store_true")
    args = parser.parse_args()
    with (nullcontext(ORIGIN) if args.live else serve()) as base, sync_playwright() as pw:
        browser = pw.chromium.launch(channel=args.channel, headless=True)
        for code, tag in LANGS.items():
            check(browser, base, code, tag)
        plain = browser.new_page(java_script_enabled=False)
        plain.goto(base + "en/")
        expect(plain.locator(".primary").first).to_be_visible()
        assert plain.locator("#film").get_attribute("href").endswith("/en.mp4")
        expect(plain.locator("#featured a")).to_have_count(4)
        browser.close()


if __name__ == "__main__":
    main()
