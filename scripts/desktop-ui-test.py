"""Exercise the shared macOS/Linux UI without a desktop, network or credentials."""
import json
import time
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

ROOT = Path(__file__).resolve().parents[1]
UI = ROOT / "src/platform/unix"
APP = (UI / "desktop.js").read_text(encoding="utf-8")
HTML = (UI / "desktop.html").read_text(encoding="utf-8")
LABELS = (UI / "unix-labels.txt").read_text(encoding="utf-8").splitlines()
TABLE = [row.split("\t") for row in (ROOT / "locales/ui.tsv").read_text(
    encoding="utf-8").splitlines() if row and not row.startswith("#")]
BRIDGE = """
window.calls = [];
const tools = ["translate","capture","clips","shots","find","qr"].map(
    id=>({id,mode:id,name:id,summary:id,icon:106}));
const cached = ["clips","shots","find","qr","new"].map((id,i)=>({
    id,name:id,summary:id,status:["打开","更新","安装","打开","安装"][i],scope:"本机"}));
let catalog = cached;
window.webkit = {messageHandlers:{snapling:{postMessage(data){
    const req = JSON.parse(data), {action,seq} = req;
    calls.push(req);
    let result = {};
    if(action==="ready") result = {icons:{},state:{...window.fixture,
        items:tools,list:false,order:[],store:[],font:18,version:"0.19.0"}};
    if(action==="store") result={store:cached,refreshing:true};
    if(action==="storePoll"){
        catalog = [...cached].reverse();
        result = {store:catalog};
    }
    if(action==="search"){
        const items = req.page.startsWith("store") ? catalog : tools;
        result.assistant = req.page === 'home' && state.assistant && !!req.text;
        result.manageAssistant = req.text === "assistant";
        result.ids = items.filter(p=>req.page==="store3" ? p.status==="更新" :
            p.id.includes(req.text)).map(p=>p.id);
    }
    if(action==="task"||action==="taskContinue")result={pending:true};
    if(action==="task"){
        window.mode=req.voice?"mic":"review";
        window.micFrames=[{type:"recording"},{type:"meter",seconds:3,bars:7},
            {type:"partial",text:"<b>临时预览</b>"}];
    }
    if(action==="taskContinue")window.mode="result";
    if(action==="taskFinish"&&window.mode==="mic")window.mode="heard";
    if(action==="taskPoll"){
        if(window.mode==="mic")result=window.micFrames.shift()||{pending:true};
        else result=({heard:{heard:"6*7"},error:{error:"Test microphone busy"},
            review:{review:"Review example",label:"OK",ticket:1,progress:"0 / 2  ·  A → B",details:"1. demo.tool"},result:{output:"42",reusable:true,progress:"2 / 2  ·  A → B"}})[window.mode];
    }
    if(action==="job") result={items:[req.text || "/tmp/shot.png"],text:"https://example.invalid/",
        png:"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII="};
    queueMicrotask(()=>window.reply({...result,seq}));
}}}};
"""


def wait_for_event(page, predicate):
    deadline = time.monotonic() + 3
    while time.monotonic() < deadline:
        if page.evaluate(predicate):
            return
        page.wait_for_timeout(20)
    raise AssertionError(predicate)


def check(page, i, lang):
    dictionary = {row[0]: row[i] for row in TABLE if row[0] in LABELS}
    assert set(dictionary) == set(LABELS), set(LABELS) - set(dictionary)
    fixture = json.dumps(dict(lang=lang, dict=dictionary))
    page.set_content(HTML.replace("/*APP*/", "window.fixture=" + fixture + ";" + BRIDGE + APP))
    page.wait_for_selector(".tile.current")
    assert page.locator("html").get_attribute("lang") == lang
    page.evaluate("window.firstTile = document.querySelector('.tile')")
    page.keyboard.press("ArrowRight")
    assert page.evaluate("firstTile.isConnected && firstTile.nextSibling.matches('.current')")
    query = page.locator("#query")
    query.dispatch_event("compositionstart")
    query.evaluate("""el=>{el.value="clips"; el.dispatchEvent(new InputEvent("input",{isComposing:true}))}""")
    page.keyboard.press("Enter")
    assert page.locator(".tile").count() == 6
    query.dispatch_event("compositionend")
    page.keyboard.press("Enter")
    page.locator("textarea").fill("<b>plain text</b>")
    page.keyboard.press("Enter")
    assert page.locator(".shelf strong").inner_text() == "<b>plain text</b>"
    page.keyboard.press("Escape")
    assert page.evaluate("calls.some(r=>r.action==='reset')")
    tabs = page.locator("#tabs button")
    tabs.nth(2).click()
    expect(page.locator("#actions button").first).to_be_enabled()
    assert page.evaluate("rows[selected].id==='clips'")
    page.locator("#actions select").select_option("3")
    expect(page.locator("#main .row")).to_have_count(1)
    assert page.evaluate("rows[0].id==='shots'")
    assert page.locator("#actions option").nth(3).inner_text().endswith("(1)")
    assert page.evaluate("document.body.scrollWidth<=innerWidth && main.scrollWidth<=main.clientWidth")
    page.keyboard.press("F5")
    tabs.nth(3).click()
    expect(page.locator("#main .row")).to_have_count(7)
    assert page.evaluate("""async()=>{
        for(let i=0;refreshing && i<100;i++)await new Promise(r=>setTimeout(r,30));
        return !refreshing;
    }""")
    assert page.evaluate("calls.filter(r=>r.action==='storePoll').length===2")
    page.locator("#main .row button").last.click()
    assert page.evaluate("calls.at(-1).action==='diagnostics'")
    tabs.first.click()
    page.locator(".tile").nth(3).click()
    page.locator(".bar button").first.click()
    page.locator(".shelf button").first.click()
    expect(page.locator(".shot-preview img")).to_have_attribute("alt", "shot.png")
    page.locator(".shot-preview button").click()
    expect(page.locator(".shelf")).to_be_visible()
    page.keyboard.press("Escape")
    page.locator(".tile").last.click()
    page.locator(".bar button").first.click()
    assert page.locator("textarea").input_value() == "https://example.invalid/"
    assert page.url == "about:blank"
    assert page.evaluate("document.body.scrollWidth<=innerWidth")
    page.keyboard.press("Escape")
    page.evaluate("state.assistant=true")
    page.evaluate("""activate({id:'qa.mixed',mode:'actions',name:'Test',permission:'Local',
        actions:[{id:'qa.mixed/file',title:'Open',summary:'PNG'},
                 {id:'qa.mixed/text',title:'Clean lines',text:true,summary:'Text'}]})""")
    page.keyboard.press("ArrowDown")
    page.keyboard.press("Enter")
    wait_for_event(page,"!tool&&!turn&&query.value==='/ Clean lines '")
    assert not page.evaluate("calls.some(r=>r.action==='task')")
    page.evaluate("""activate({id:'qa.table',mode:'actions',name:'Check',permission:'Local',
        actions:[{id:'qa.table/inspect',title:'<Check>',summary:'Order + SKU'}]})""")
    expect(page.get_by_role("button", name="<Check>")).to_be_visible()
    page.get_by_role("button", name="<Check>").click()
    wait_for_event(page,"calls.some(r=>r.action==='task'&&r.text==='snapling-action/qa.table/inspect')")
    wait_for_event(page,"document.querySelector('.result')?.textContent==='Review example'")
    query.press("Escape")
    wait_for_event(page,"!turn")
    assert not page.evaluate("calls.some(r=>r.action==='taskContinue')")

    query.fill("assistant")
    wait_for_event(page, "rows[0]?.assistant===true")
    query.press("Enter")
    # The bridge passes the typed query. Rust strips only exact shortcut names
    # before sending stdin, and must preserve natural-language drafts.
    wait_for_event(page, "calls.some(r=>r.action==='assistant'&&r.text==='assistant')")
    query.fill("Check this table")
    query.press("Control+Shift+Enter")
    wait_for_event(page, "calls.some(r=>r.action==='task'&&r.text==='Check this table')")
    wait_for_event(page,"document.querySelector('.result')?.textContent==='Review example'")
    query.press("Enter")
    assert not page.evaluate("calls.some(r=>r.action==='taskContinue')")
    expect(page.locator("main details")).to_contain_text("demo.tool")
    page.locator("main button").last.click()
    wait_for_event(page,"document.querySelector('.result')?.textContent==='42'")
    expect(page.locator("main .dictation")).to_have_text("2 / 2  ·  A → B")
    before = page.evaluate("calls.filter(r=>r.action==='task').length")
    query.press("Control+j")
    wait_for_event(page,"!turn&&query.value==='42'")
    assert page.evaluate("calls.filter(r=>r.action==='task').length") == before
    query.fill("keep this")
    query.press("Control+m")
    wait_for_event(page,"document.querySelector('.preview')?.textContent.includes('临时预览')")
    assert query.input_value()=="keep this"
    assert page.locator(".meter i.on").count()==7 and not page.locator(".preview b").count()
    assert page.locator(".clock").inner_text()=="0:03 / 0:30"
    assert page.evaluate("document.body.scrollWidth<=innerWidth")
    query.press("Escape")
    assert query.input_value()=="keep this"
    query.press("Control+m")
    page.evaluate("window.mode='error'")
    wait_for_event(page,"turn?.retry===true")
    query.press("Control+m")
    wait_for_event(page,"turn?.voice===true")
    query.fill("typed while listening")
    wait_for_event(page,"!turn && query.value==='typed while listening'")
    query.fill("A-replace-B")
    query.evaluate("el=>el.setSelectionRange(2,9)")
    query.press("Control+m")
    wait_for_event(page,"turn?.voice===true")
    query.press("Enter")
    wait_for_event(page,"!turn&&query.value==='A-6*7-B'")
    query.fill("replace")
    query.select_text()
    query.press("Control+m")
    wait_for_event(page,"turn?.voice===true")
    query.press("Control+m")
    wait_for_event(page,"!turn&&query.value==='6*7'")
    wait_for_event(page, "rows[0]?.assistant===true && !scheduledSearch")
    query.dispatch_event("keydown", {"key":"Enter","repeat":True})
    assert not page.evaluate("calls.some(r=>r.action==='task'&&r.text==='6*7')")
    query.press("Enter")
    wait_for_event(page,"calls.some(r=>r.action==='task'&&r.text==='6*7')")
    query.press("Escape")
    assert page.evaluate("calls.filter(r=>r.action==='assistant').length===1")
    assert page.evaluate("!turn&&document.body.scrollWidth<=innerWidth")
    print(lang, "keyboard, composition, shelf, store, diagnostics, QR and optional assistant passed")


with sync_playwright() as driver:
    browser = driver.chromium.launch(channel="chrome")
    for i, lang in enumerate(["zh-CN", "en-US", "ja-JP", "ko-KR"]):
        errors = []
        page = browser.new_page(viewport={"width": 460, "height": 360}, offline=True,
                                color_scheme="dark" if i % 2 else "light")
        page.set_default_timeout(4000)
        page.on("pageerror", lambda error: errors.append(str(error)))
        check(page, i, lang)
        assert not errors, errors
        page.close()
    browser.close()
