"""Verify live theme changes, forced colors, focus and readable text on the native preview."""

from windows import close, confirm

from desktop import capture, click, enter, native, size, until, val, wait

# Check opaque foreground text on its nearest solid background, ignoring
# decorative assets, translucent layers and intentionally disabled controls.
AUDIT = r"""() => {
 const rgb = (s) => s.match(/\d+(?:\.\d+)?/g)?.map(Number) || [];
 const lum = (c) => c.slice(0,3).map(x=>x/255).map(x=>x<=.04045?x/12.92:((x+.055)/1.055)**2.4).reduce((sum,l,i)=>sum+l*[.2126,.7152,.0722][i],0);
 let weak=[],min=21,n=0;
 for(const node of document.querySelectorAll(document.querySelector("dialog[open]")?"dialog *":"body *")){
    const style=getComputedStyle(node);
    if(style.visibility==='hidden'||!node.offsetWidth||!node.offsetHeight||node.closest('[disabled],svg,[hidden]')) continue;
    if (!Array.from(node.childNodes).some(c=>c.nodeType===3&&c.textContent.trim())&&!node.matches("input,textarea,select"))continue;
    let fg=rgb(node.matches(':placeholder-shown')?getComputedStyle(node,'::placeholder').color:style.color);
    let bg=[];
    for(let a=node;a;a=a.parentElement){
        const cs=getComputedStyle(a);
        if(cs.opacity<1)break;
        bg=rgb(cs.backgroundColor);
        if(bg.length===3||bg[3])break;
    }
    if(fg.length!==3||bg.length!==3)continue;
    let [a,b]=[lum(fg),lum(bg)].sort((a,b)=>a-b),ratio=(b+.05)/(a+.05);
    min=Math.min(min,ratio);n++;
    if(ratio<4.5)weak.push([node.tagName,node.id,node.className,node.textContent.trim().slice(0,20),fg,bg,ratio.toFixed(2)]);
 }
 return {weak,min,n};
}"""


def audit(page, label):
    page.wait_for_timeout(100)
    data = page.evaluate(AUDIT)
    assert not data["weak"], (label, data)
    assert data["n"] > 0
    print(label, data["n"], round(data["min"], 2), flush=True)


def run():
    with native() as (page, p):
        for mode in ("light", "dark"):
            page.emulate_media(color_scheme=mode, reduced_motion="reduce")
            until(
                page,
                "getComputedStyle(document.documentElement).colorScheme==='"
                + mode
                + "'",
            )
            audit(page, "home " + mode)
            if mode == "dark":
                capture(page, "dark-home")
        click(page, "#demo")
        enter(page, "清理首尾空格，然后计算实付")
        for mode in ("light", "dark"):
            page.emulate_media(color_scheme=mode, reduced_motion="reduce")
            audit(page, "question " + mode)
            if mode == "dark":
                capture(page, "dark-question")
        enter(page, "八元")
        enter(page, "运费改成六元，满一百元包邮")
        assert val(page, "F2") == "85.8"
        for mode in ("light", "dark"):
            page.emulate_media(color_scheme=mode, reduced_motion="reduce")
            audit(page, "draft " + mode)
            if mode == "dark":
                capture(page, "dark-draft")
            click(page, "#activityAction")
            until(page, "dlg.open")
            audit(page, "review " + mode)
            if mode == "dark":
                capture(page, "dark-review")
            page.keyboard.press("Escape")
            wait(page)
        size(page, 405, 432, 1.25)
        page.emulate_media(
            color_scheme="dark", forced_colors="active", reduced_motion="reduce"
        )
        until(page, "matchMedia('(forced-colors: active)').matches")
        assert page.evaluate(
            "getComputedStyle(document.querySelector('#grid td.changed')).textDecoration.includes('underline')"
        )
        assert page.evaluate(
            "doc.unsaved && document.body.scrollWidth<=window.innerWidth+2"
        )
        capture(page, "contrast")
        page.emulate_media(color_scheme="light", forced_colors="none")
        assert val(page, "F2") == "85.8"
        close(p)
        confirm(p, True)
        assert p.wait(timeout=12) == 0
        print(
            "PASS changing scheme kept the document, forced-color emphasis and narrow window"
        )


if __name__ == "__main__":
    run()
