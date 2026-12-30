"""Check the desktop and mobile site with an installed Chrome or Edge and Playwright."""
import argparse
from contextlib import nullcontext
from pathlib import Path
from runpy import run_path
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright

serve = run_path(str(Path(__file__).with_name("preview.py")))["serve"]
ORIGIN = "https://snapling.net/"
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
    quality = page.locator("#film-quality").input_value()
    dimensions = {"hd": (1920, 1080), "lite": (960, 540)}
    if direct:
        assert quality == "lite"  # narrow viewport
    assert (w, h) == dimensions[quality] and abs(duration - 22) < .1, (w, h, duration)
    assert video.evaluate("v => v.currentSrc.endsWith('-lite.mp4')") == (quality == "lite")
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
    if ok:
        expect(page.locator('.chapters [aria-current]')).to_have_attribute('data-time', str(at))
    assert ok, f"Chapter {at} did not play on {page.url}"
    page.keyboard.press("Escape")
    expect(player).to_be_hidden()
    if not direct:
        page.wait_for_url("**/#contact")
    expect(page.locator("#film")).to_be_focused()
    expect(video).to_have_js_property("paused", True)
    assert video.evaluate("v => v.paused && !v.hasAttribute('src')")
    if not direct:
        page.go_forward()
        expect(player).to_be_visible()
        page.locator("#stop").click()
        expect(player).to_be_hidden()


def movie_slow(browser, base):
    # Hold metadata open and skip ahead on the JS clock. Native network events
    # may arrive later, but the retry action must not depend on them.
    page = browser.new_page(viewport={"width": 390, "height": 800})
    page.clock.install()
    page.goto(base + "en/")
    held = []
    page.route("**/media/en-lite.mp4", lambda route: held.append(route))
    with page.expect_request("**/media/en-lite.mp4"):
        page.locator("#film").click()
    page.clock.fast_forward(8500)
    status = page.locator("#film-status")
    expect(status).to_have_text(status.get_attribute("data-progress"))
    expect(page.locator("#film-retry")).to_be_visible()
    expect(page.locator(".film-end a")).to_be_visible()
    assert len(held) == 1
    page.locator("#stop").click()
    expect(page.locator("video")).to_have_js_property("src", "")
    for route in held:
        route.abort()
    page.close()


def chapter_recovery(browser, base):
    # Serve the real header and first frames, then hold further ranges open.
    # A chapter seek can hang in this state with neither progress nor errors.
    data = (Path(__file__).parent / "media/en-lite.mp4").read_bytes()
    size = 130000
    for action in ("recover", "pause", "close", "offline"):
        page = browser.new_page(viewport={"width": 390, "height": 790})
        page.clock.install()
        page.goto(base + "en/")
        held = []
        calls = []
        restored = False

        def serve_range(route):
            calls.append(route.request.headers.get("range", ""))
            if restored and action == "recover":
                route.continue_()
            elif len(calls) == 1:
                route.fulfill(status=206, body=data[:size], headers={
                    "Content-Type": "video/mp4", "Accept-Ranges": "bytes",
                    "Content-Range": f"bytes 0-{size - 1}/{len(data)}", "Content-Length": str(size),
                })
            else:
                held.append(route)

        page.route("**/media/en-lite.mp4", serve_range)
        page.locator("#film").click()
        video = page.locator("video")
        expect(video).to_have_js_property("videoWidth", 960)
        page.locator('button[data-time="13"]').click()
        expect(video).to_have_js_property("seeking", True)
        expect(video).to_have_js_property("paused", False)
        # Media events come from the browser, separately from the JS clock.
        page.wait_for_timeout(400)
        assert held, "expected the chapter to request unbuffered data"
        if action == "pause":
            video.evaluate("v => v.pause()")
        elif action == "close":
            page.locator("#stop").click()
            expect(page.locator("#player")).to_be_hidden()
            expect(video).to_have_js_property("src", "")
            expect(video).to_have_js_property("paused", True)
        initial = len(calls)
        restored = True
        page.clock.fast_forward(7000)
        if action == "recover":
            # Replacing the source also clears 'seeking' briefly. Wait for
            # decoded media at the requested chapter before checking the flags.
            expect(video).to_have_js_property("readyState", 4)
            expect(video).to_have_js_property("seeking", False)
            expect(video).to_have_js_property("paused", False)
            expect(page.locator('.chapters [aria-current]')).to_have_attribute("data-time", "13")
            assert video.evaluate("v => v.currentTime >= 13 && v.readyState >= 3")
        elif action == "offline":
            page.wait_for_timeout(400)
            page.clock.fast_forward(12000)
            expect(page.locator("#film-retry")).to_be_visible()
            assert len(calls) == initial + 1, calls
        else:
            page.wait_for_timeout(250)
            assert len(calls) == initial, calls
        for route in held:
            route.abort()
        page.close()


def movie_retry(browser, base):
    # Simulate a failed media request in this isolated tab, then let the retry
    # use the actual file. The download option should stay usable throughout.
    page = browser.new_page(viewport={"width": 320, "height": 700})
    page.goto(base + "en/")
    page.route("**/media/en-lite.mp4", lambda route: route.abort())
    page.locator("#film").click()
    retry = page.locator("#film-retry")
    status = page.locator("#film-status")
    expect(retry).to_be_visible()
    expect(status).to_have_text(status.get_attribute("data-error"))
    expect(page.locator(".film-end a")).to_be_visible()
    page.unroute("**/media/en-lite.mp4")
    retry.click()
    expect(retry).to_be_hidden()
    expect(page.locator("video")).to_have_js_property("paused", False, timeout=15000)
    expect(page.locator("video")).to_have_js_property("seeking", False, timeout=15000)
    assert page.locator("video").evaluate("""v => new Promise(resolve => {
        const playing = () => {
            if (v.currentTime > 0 && !v.paused) resolve(true);
        };
        playing();
        v.ontimeupdate = playing;
        v.onerror = () => resolve(false);
        setTimeout(() => resolve(false), 20000);
    })""")
    expect(status).not_to_have_text(status.get_attribute("data-error"))
    video = page.locator("video")
    expect(video).to_have_js_property("videoWidth", 960)
    if base != ORIGIN:
        # Emulate a partially buffered file after the real retry. A nearby
        # chapter should keep the active download, then seek on progress.
        video.evaluate("""v => {
            Object.defineProperty(v, "buffered", {
                configurable: true, value: {length: 1, start: () => 0, end: () => 3}
            });
        }""")
        page.locator('button[data-time="6"]').click()
        expect(status).to_have_text(status.get_attribute("data-progress"))
        expect(video).to_have_js_property("paused", True)
        assert video.evaluate("v => v.currentTime < 6")
        video.evaluate("""v => {
            delete v.buffered;
            v.dispatchEvent(new Event("progress"));
        }""")
        expect(video).to_have_js_property("paused", False, timeout=8000)
        expect(video).to_have_js_property("seeking", False)
        assert video.evaluate("v => v.currentTime >= 6")
    at = video.evaluate("v => { v.pause(); return v.currentTime; }")
    page.locator("#film-quality").select_option("hd")
    expect(video).to_have_js_property("videoWidth", 1920, timeout=20000)
    expect(video).to_have_js_property("seeking", False, timeout=15000)
    expect(video).to_have_js_property("paused", True)
    assert abs(video.evaluate("v => v.currentTime") - at) < .15
    assert page.locator(".film-end a").get_attribute("href").endswith("/en.mp4")
    expect(retry).to_be_hidden()
    page.keyboard.press("Escape")
    expect(page.locator("#player")).to_be_hidden()
    page.close()


def gestures(page):
    phrase = page.locator("#phrase")
    answer = page.locator("#answer")
    initial = answer.inner_text()
    sample = page.locator("#phrase-text").inner_text()
    page.locator("#direction").click()
    expect(answer).to_have_text(sample)
    expect(page.locator("#phrase-text")).to_have_text(initial)
    page.locator("#direction").click()
    expect(answer).to_have_text(initial)
    page.locator("#gesture").click(button="middle")
    expect(answer).to_be_visible()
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
    compare = page.locator("#compare")
    compare.press("Home")
    expect(ticket).to_be_hidden()
    compare.press("ArrowRight")
    expect(compare).to_have_value("1")
    expect(ticket).to_be_visible()
    rect = page.locator("#ticket").bounding_box()
    y = rect["y"] + rect["height"] / 2
    page.mouse.move(rect["x"] + 10, y)
    page.mouse.down()
    page.mouse.move(rect["x"] + rect["width"] / 2, y, steps=5)
    page.mouse.up()
    assert 48 <= int(compare.input_value()) <= 52
    expect(page.locator("#ticket .original")).to_be_visible()
    expect(ticket).to_be_visible()
    page.locator("#result-view").click()
    expect(compare).to_have_value("100")
    page.locator("#source-view").click()
    expect(compare).to_have_value("0")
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
    query.press("Enter")
    expect(page.locator("#empty a")).to_be_focused()
    assert page.locator("#empty a").get_attribute("href").endswith("#q=nothing-matches-this")
    page.locator("#clear").click()
    expect(row).to_have_count(6)
    query.fill("tts")
    expect(row).to_have_count(1)
    assert row.get_attribute("href").endswith("#id=studio.voiceover")
    expect(row.locator(".required")).to_contain_text("0.15")
    query.fill("SKU")
    expect(row).to_have_count(1)
    assert row.get_attribute("href").endswith("#id=shopdesk.inventory-check")
    expect(row.locator(".required")).to_contain_text("0.10")
    page.locator("#clear").click()
    expect(page.locator(".steps li")).to_have_count(3)
    page.locator("#copy-page").click()
    canonical = page.locator('link[rel="canonical"]').get_attribute("href")
    assert page.evaluate("window.testCopy") == canonical + "#start"
    page.locator(".digest summary").click()
    page.locator("#copy-hash").click()
    assert page.evaluate("window.testCopy") == page.locator("#checksum").text_content()
    assert page.locator("#versions a").last.get_attribute("href").endswith("#v=0.8")
    page.locator(".questions summary").first.click()
    expect(page.locator(".questions details p").first).to_be_visible()
    setup = page.locator("#install-help")
    expect(setup.locator("summary")).to_contain_text("Windows")
    expect(setup.locator("summary")).to_contain_text("5")
    setup.locator("summary").click()
    expect(setup.locator("p")).to_be_hidden()
    page.evaluate("location.hash='install-help'")
    expect(setup.locator("p")).to_be_visible()
    page.go_back()
    page.wait_for_url("**/#contact")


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
    assert [urlsplit(u).path for u in requests if "/railway" in u] == ["/assets/railway-wide.webp"]
    page.evaluate("document.fonts.ready")
    for width in (320, 360, 390, 768, 821, 955, 1024, 1280, 1440):
        page.set_viewport_size({"width": width, "height": 840})
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), (code, width)
        assert page.locator("h1").evaluate("h => h.offsetHeight / parseFloat(getComputedStyle(h).lineHeight) < 2.2"), (code, width)
    page.locator(".contact-link").click()
    expect(page.locator("#email")).to_be_in_viewport()
    email = page.locator("#email").text_content()
    assert page.locator("#email").get_attribute("href") == "mailto:" + email + "?subject=Snapling"
    page.locator("#copy-email").click()
    assert page.evaluate("window.testCopy") == email
    gestures(page)
    assert not any(urlsplit(url).path.endswith(".mp4") for url in requests)
    assert all(url.startswith(base) for url in requests), requests
    movie(page, direct=False)
    page.set_viewport_size({"width": 390, "height": 844})
    requests.clear()
    page.goto(base + code + "/#film")
    # Resizing the previous document may already have warmed the image cache.
    assert page.locator(".scenery").evaluate("img => img.currentSrc.endsWith('/assets/railway-small.webp')")
    assert not any("/railway-wide" in u for u in requests)
    movie(page, direct=True)
    page.locator("#more summary").click()
    expect(page.locator("#more a").first).to_be_visible()
    page.keyboard.press("Escape")
    expect(page.locator("#more a").first).to_be_hidden()
    page.locator("#more summary").click()
    page.locator('#more a[href="#contact"]').click()
    expect(page.locator("#email")).to_be_in_viewport()
    page.evaluate("() => { navigator.clipboard.writeText = async () => { throw Error('blocked'); }; }")
    page.locator("#copy-email").click()
    assert page.evaluate("getSelection().toString()") == email
    page.locator("#language summary").click()
    expect(page.locator("#language a")).to_have_count(4)
    change_to = "ja" if code == "en" else "en"
    page.locator(f'#language a[lang="{LANGS[change_to]}"]').click()
    expect(page.locator("html")).to_have_attribute("lang", LANGS[change_to])
    assert page.url.endswith("/#contact")
    expect(page.locator("#email")).to_be_in_viewport()
    page.goto(base)
    expect(page.locator("html")).to_have_attribute("lang", language)
    assert not issues, issues
    print(f"{language}: layout, gestures, privacy, language links, playback and seeking passed")
    ctx.close()


def privacy(browser, base, code, tag):
    page = browser.new_page(java_script_enabled=False)
    page.goto(base + code + "/")
    page.locator(f'footer a[href="../{code}/privacy/"]').click()
    expect(page).to_have_url(base + code + "/privacy/")
    expect(page.locator("html")).to_have_attribute("lang", tag)
    expect(page.locator('a[aria-current="page"]')).to_have_count(1)
    expect(page.locator("section")).to_have_count(9)
    expect(page.locator("a.email")).to_have_text("guojeff7@gmail.com")
    assert page.locator("img").evaluate("img => img.complete && img.naturalWidth > 0")
    for width in (320, 390, 1024, 1440):
        page.set_viewport_size({"width": width, "height": 810})
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    page.close()


def desktop_guidance(browser, base):
    for platform, visible in (("MacIntel", True), ("Linux x86_64", True), ("Win32", False)):
        page = browser.new_page(reduced_motion="reduce")
        page.add_init_script(f"""Object.defineProperty(navigator, "userAgentData", {{value: undefined}});
          Object.defineProperty(navigator, "platform", {{value: "{platform}"}});""")
        page.goto(base + "en/")
        expect(page.locator("#desktop-guide")).to_be_visible()
        href = page.locator("#desktop-primary").get_attribute("href")
        if visible:
            assert href == ("#macos" if platform == "MacIntel" else "#linux")
            expect(page.locator("#desktop-version")).to_contain_text("Preview")
            page.locator("#desktop-primary").click()
            expect(page.locator(href)).to_be_in_viewport()
        else:
            assert href.endswith(".exe")
        assert page.locator(".packages .package a:not(.sum)").count() == 4
        page.close()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--channel", choices=["chrome", "msedge"], default="chrome")
    parser.add_argument("--live", action="store_true")
    args = parser.parse_args()
    with (nullcontext(ORIGIN) if args.live else serve()) as base, sync_playwright() as pw:
        browser = pw.chromium.launch(channel=args.channel, headless=True)
        for code, tag in LANGS.items():
            privacy(browser, base, code, tag)
            check(browser, base, code, tag)
        if not args.live:
            desktop_guidance(browser, base)
            movie_slow(browser, base)
            chapter_recovery(browser, base)
        movie_retry(browser, base)
        plain = browser.new_page(java_script_enabled=False)
        plain.goto(base + "en/")
        expect(plain.locator(".primary").first).to_be_visible()
        assert plain.locator("#film").get_attribute("href").endswith("/en.mp4")
        expect(plain.locator("#email")).to_be_visible()
        expect(plain.locator("#copy-email")).to_be_hidden()
        expect(plain.locator("#featured a")).to_have_count(6)
        browser.close()


if __name__ == "__main__":
    main()
