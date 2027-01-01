// Local pages only. Manifest labels and model output are always text nodes.
"use strict";
const $ = id => document.getElementById(id);
const main = $("main"), query = $("query"), actions = $("actions"), tabs = $("tabs"), pager = $("pager");
const pending = new Map();
let seq = 0, state, icons, section = "home", tool, selected = 0, rows = [], drag, poll, epoch = 0, busy = false;
let storeTab=0, refreshing=false, refreshedAt=0, composing=false;
let noticeTimeout, searchToken = 0, columns = 4;
const tr = key => state.dict[key] || key;
function node(tag, parent, text, cls = "") {
    const el = document.createElement(tag);
    el.className = cls;
    if (text !== undefined) el.textContent = text;
    if (parent) parent.append(el);
    return el;
}
function btn(parent, key, fn, cls = "", label = key) {
    const el = node("button", parent, tr(key), cls);
    el.title = tr(label);
    el.setAttribute("aria-label", tr(label));
    el.onclick = e => { e.stopPropagation(); if (!busy) fn(); };
    return el;
}
function img(parent, key) {
    const el = node("img", parent);
    el.alt = "";
    el.draggable = false;
    el.src = icons[key] || icons[106];
}
function notify(msg = "", error = false) {
    clearTimeout(noticeTimeout);
    $("notice").textContent = msg || (tool ? tool.name : "Snapling   ·   " + state.version);
    $("notice").className = error ? "grow error" : "grow muted";
    if (msg && !busy && !error) noticeTimeout = setTimeout(() => notify(), 4300);
}
function send(action, data = {}) {
    return new Promise(resolve => {
        pending.set(++seq, resolve);
        window.webkit.messageHandlers.snapling.postMessage(JSON.stringify({...data, action, seq}));
    });
}
window.reply = reply => {
    const resolve = pending.get(reply.seq);
    pending.delete(reply.seq);
    if (resolve) resolve(reply);
};
async function run(action, data = {}, quiet = false) {
    if (busy) return;
    const current = epoch;
    if (!quiet) {
        busy = true;
        document.body.setAttribute("aria-busy","true");
        notify(tr("处理中…"));
    }
    const reply = await send(action, data);
    if (!quiet) { busy = false; document.body.removeAttribute("aria-busy"); }
    if (current !== epoch) return;
    if (reply.state) state = reply.state;
    if (!quiet || reply.error || reply.notice)
        notify(reply.cancel ? "" : reply.error || reply.notice, !!reply.error);
    return reply.error ? undefined : reply;
}
function size() { return grid() ? columns * 3 : 4; }
function grid() { return section === "home" && !state.list && !query.value.trim(); }
function layout() {
    document.documentElement.lang = state.lang;
    document.documentElement.style.setProperty("--reading",state.font+"px");
    query.placeholder = tr(section === "home" ? (state.assistant ? "搜索工具，或描述任务" : "搜索工具，或输入文字翻译") : "搜索插件");
    query.setAttribute("aria-label", query.placeholder);
    query.hidden = !!tool || section === "prefs";
    $("title").hidden = !query.hidden;
    $("title").textContent = tool ? tool.name : tr("设置");
    actions.replaceChildren(); tabs.replaceChildren(); pager.replaceChildren();
    if (tool) btn(actions,"←  "+tr("返回"),back);
    else {
        for (const [id,key] of [["home","首页"],["plugins","插件管理"],["store","插件商店"],["prefs","设置"]])
            btn(tabs,key,()=>navigate(id),section === id ? "active" : "");
        if (section === "home" && state.assistant) {
            const mic=btn(actions,"语音输入",()=>startTask(true),"mic","语音输入");
            mic.title+="  Ctrl / ⌘ + M";
            mic.setAttribute("aria-keyshortcuts","Control+m Meta+m");
            btn(actions,"助手",()=>run("assistant",{text:""}),"ghost","轻划助手");
        }
        if (section === "home") btn(actions,state.list ? "▦" : "☷",()=>saveLayout(!state.list,state.order),"ghost",state.list ? "宫格" : "列表");
        if (section === "store") {
            const pick=node("select",actions);
            pick.setAttribute("aria-label",tr("插件商店"));
            const count=state.store.filter(p=>p.status==="更新").length;
            ["全部","本机","AI","可更新","已安装"].forEach((label,index)=>{
                const suffix=index===3 && count ? " ("+count+")" : "";
                node("option",pick,tr(label)+suffix).value=String(index);
            });
            pick.value=String(storeTab);
            pick.onchange=()=>{storeTab=Number(pick.value);selected=0;search();query.focus()};
            btn(actions,"刷新",()=>refresh()).disabled=refreshing;
        }
        if (section === "plugins") btn(actions,"导入插件…",()=>change("import"));
        btn(actions,"×",()=>send("quit"),"ghost","关闭");
    }
}
// Only poll while one explicit turn is running. Stale replies cannot update a
// newer query or turn. All model output and tool descriptions are text nodes.
let turn;
function cancelTask(restore=true) {
    if(!turn)return;
    clearTimeout(turn.timer);
    if(!turn.done)send("taskCancel");
    turn=null;
    if(restore){layout();notify();query.focus();onQuery()}
}
function showTask(message,label,action){
    main.replaceChildren();
    main.className="";
    if(turn.progress){
        const strip=node("div",main,undefined,"dictation");
        strip.setAttribute("role","status");
        const summary=node("span",strip,turn.progress,"grow clip");
        summary.title=turn.progress;
    }
    const body=node("div",main,message,"result");
    body.setAttribute("role","status");
    body.tabIndex=0;
    const bar=node("div",main,undefined,"bar");
    btn(bar,turn.done?"返回工具":"取消",()=>cancelTask());
    if(label)btn(bar,label,action,"primary");
}
// Keep controls mounted while audio feedback changes. Interim words are
// display-only; the final transcript is the only event that edits the query.
function showDictation(active){
    showTask(tr("按 Enter 结束，Esc 取消"),"停止听写",finishVoice);
    active.preview=main.querySelector(".result");
    active.preview.classList.add("preview");
    const strip=node("div",null,undefined,"dictation");
    active.status=node("span",strip,tr("正在启动听写…"),"grow clip");
    active.status.setAttribute("role","status");
    const meter=node("div",strip,undefined,"meter");
    meter.setAttribute("aria-hidden","true");
    active.bars=Array.from({length:12},()=>node("i",meter));
    active.clock=node("span",strip,"0:00 / 0:30","clock");
    active.preview.before(strip);
}
function decoding(active){
    active.voice=false;
    actions.querySelector(".stopVoice")?.remove();
    const stop=main.querySelector(".bar .primary");
    if(stop===document.activeElement)query.focus();
    stop?.remove();
    active.status.textContent=tr("正在识别…");
    if(!active.hasPreview)active.preview.textContent=tr("Esc 取消");
    for(const bar of active.bars)bar.classList.remove("on");
}
function voiceUpdate(active,r){
    if(!active.voice)return;
    switch(r.type){
        case "recording":
            active.status.textContent=tr("正在听，请说普通话…");
            break;
        case "meter":
            active.bars.forEach((bar,i)=>bar.classList.toggle("on",i<r.bars));
            if(active.seconds!==r.seconds){
                active.seconds=r.seconds;
                active.clock.textContent="0:"+String(r.seconds).padStart(2,"0")+" / 0:30";
                active.clock.classList.toggle("ending",r.seconds>=25);
            }
            break;
        case "partial":
            active.hasPreview=true;
            active.preview.textContent=r.text;
            active.preview.scrollTop=active.preview.scrollHeight;
            break;
        case "decoding":decoding(active);break;
    }
}
function retryVoice(){
    if(!turn?.retry)return;
    cancelTask(false);
    startTask(true);
}
async function nextTask(action,data={}) {
    const active=turn;
    if(!active)return;
    active.timer=0;
    const r=await send(action,data);
    if(active!==turn)return;
    if(r.pending||r.type){
        if(r.type)voiceUpdate(active,r);
        // Drain ready replies promptly and back off for slow tools. Only one
        // poll can be in flight; no timer remains during review or at rest.
        active.delay=r.type || action!=="taskPoll" ? 16 : Math.min(active.voice?85:180,active.delay*2);
        active.timer=setTimeout(()=>nextTask("taskPoll"),active.delay);
        return;
    }
    active.voice=false;
    actions.querySelector(".stopVoice")?.remove();
    active.progress=r.progress||"";
    if(r.review){
        showTask(r.review,r.label,()=>{
            showTask(tr("处理中…"));
            nextTask("taskContinue");
        });
        if(r.details){
            const disclosure=node("details",main);
            node("summary",disclosure,tr(r.progress?"步骤详情":"发送详情"));
            node("div",disclosure,r.details,"result");
        }
        return;
    }
    active.done=true;
    if(r.heard?.trim()){
        const {from,to}=active;
        query.setRangeText(r.heard.replace(/[\r\n]+/g," "),from,to,"end");
        cancelTask();
        return;
    }
    if(r.opened || r.handoff){
        const p=items().find(x=>x.id===r.handoff);
        // An external component opens its own window and leaves this launcher
        // alive. Restore the home controls before handing off.
        cancelTask(!p || p.mode==="component");
        if(p)activate(p);
        return;
    }
    if(typeof r.output==="string"){
        if(r.toolName && !active.progress)notify(r.toolName);
        showTask(r.output||tr("结果为空"),"复制结果",async()=>{
            if(await run("copy",{text:r.output}))notify(tr("已复制"));
        });
        if(r.reusable){
            active.reuse=()=>{
                if(turn!==active)return;
                query.setRangeText(r.output,0,query.value.length,"end");
                cancelTask();
            };
            const button=btn(main.querySelector(".bar"),"接着用",active.reuse);
            button.title+="  Ctrl / ⌘ + J";
            button.setAttribute("aria-keyshortcuts","Control+j Meta+j");
        }
    }else if(active.dictation && r.error){
        active.retry=true;
        showTask(r.error,"重试听写",retryVoice);
    }else showTask(r.notice||r.error||tr("没有识别到语音"));
}
function finishVoice(){
    if(!turn?.voice)return;
    decoding(turn);
    send("taskFinish");
    if(turn.timer){
        clearTimeout(turn.timer);
        turn.delay=16;
        turn.timer=setTimeout(()=>nextTask("taskPoll"),16);
    }
}
function startTask(voice=false, command=query.value){
    if(turn||busy||composing||tool||section!=="home"||!state.assistant)return;
    clearTimeout(scheduledSearch);scheduledSearch=0;searchToken++;
    turn={voice,dictation:voice,delay:16,from:query.selectionStart,to:query.selectionEnd};
    actions.replaceChildren();pager.replaceChildren();tabs.replaceChildren();
    if(voice)btn(actions,"■",finishVoice,"ghost stopVoice","停止听写");
    btn(actions,"×",()=>cancelTask(),"ghost","取消");
    query.focus();
    notify(tr("轻划助手"));
    if(voice)showDictation(turn);
    else showTask(tr("处理中…"));
    nextTask("task",{text:voice?"":command,voice});
}
function navigate(where, preserve = false) {
    cancelTask(false);
    if(busy)return;
    composing=false;
    clearTimeout(poll);
    epoch++; searchToken++;
    if (tool) send("reset");
    tool = null; section = where;
    if (!preserve) { query.value = ""; selected = 0; }
    rows = [];
    main.replaceChildren(); main.className = "";
    layout(); notify();
    if (where === "prefs") return prefs();
    query.focus();
    if(where==="store" && (refreshing || !refreshedAt || Date.now()-refreshedAt>300000)) refresh();
    else search();
}
function back() {
    if (busy) return;
    if (tool?.resume) {
        const resume=tool.resume;
        activate(resume);
        return;
    }
    navigate(section,true);
}
async function saveLayout(list,order) {
    if (await run("layout",{list,order})) { layout(); search(); }
}
async function change(action,id) {
    if (await run(action,{id})) { layout(); search(); }
}
async function refresh() {
    if (refreshing) {search();return}
    refreshing=true;
    layout();
    notify(tr("正在刷新目录…"));
    let request="store";
    while(true) {
        const result=await send(request);
        if(result.store) state.store=result.store;
        if(!result.refreshing){
            refreshing=false;
            state.offline=!!(result.offline || result.error);
            if(!state.offline)refreshedAt=Date.now();
        }
        if(section==="store" && !tool && (result.store || !refreshing)) {
            layout();
            notify(result.error || (refreshing?tr("正在刷新目录…"):""),!!result.error);
            search(true);
        }
        if(!refreshing)return;
        await new Promise(done=>setTimeout(done,180));
        request="storePoll";
    }
}
function prefs() {
    const options = [
        ["settings","模型设置",state.model || tr("请选择模型")],
        ["language","语言与阅读",state.lang+"   ·   "+state.font+" px"],
        ["service","唤醒与快捷键",(state.service ? "✓   " : "")+tr("鼠标中键")+"   ·   Alt + Q"],
        ["startup","开机自启",tr(state.startup ? "已开启" : "已关闭")],
        ["update","检查更新","Snapling  "+state.version],
        ["about","关于轻划","snapling.net"],
        ["diagnostics","复制诊断信息",tr("仅包含版本、环境和本机状态")]
    ];
    for (const [action,name,desc] of options) {
        const row = node("div",main,undefined,"row");
        const info = node("div",row,undefined,"grow");
        node("strong",info,tr(name));
        node("small",info,desc);
        const button = btn(row,"›",async()=>{
            if(action==="settings")return models();
            if ((await run(action))?.state) navigate("prefs");
        },"ghost",name);
        row.onclick = e=>{if(!button.contains(e.target))button.click()};
    }
    node("small",main,tr("开启后，中键会尝试读取选区并将文字发送给当前模型。"));
    if (state.service) btn(main,"退出轻划",async()=>{if(await run("service"))send("quit")});
}
async function models(resume) {
    const data = await run("models");
    if (!data) return;
    tool={name:tr("模型设置"),resume};
    epoch++;layout();
    main.replaceChildren();
    const form=node("div",main,undefined,"form models");
    const left=node("div",form),right=node("div",form);
    const search=node("input",left);
    search.placeholder=tr("选择服务商");
    search.setAttribute("aria-label",tr("选择服务商"));
    const list=node("div",left,undefined,"providers");
    let current=data.services.find(p=>p.id===data.provider)||data.services[0];
    const render=()=>{
        list.replaceChildren();
        for (const p of data.services) {
            if(!(p.id+" "+p.name).toLowerCase().includes(search.value.trim().toLowerCase()))continue;
            const row=btn(list,"",()=>{current=p;render();detail()},"line "+(current===p?"active":""),p.name);
            img(row,p.id);
            node("span",row,p.name,"clip");
        }
    };
    const detail=()=>{
        right.replaceChildren();
        const header=node("div",right,undefined,"line");
        img(header,current.id);
        node("strong",header,current.name);
        if (!current.models.length) {
            node("p",right,tr("缺少当前平台的 Pi 内核，请检查 kernel 目录。"),"muted");
            return;
        }
        node("p",right,tr("选择模型（使用时会向服务商发送原文）"),"muted");
        const models=select(right,current.models,current.current);
        models.setAttribute("aria-label",tr("模型"));
        const params=()=>({id:current.id,model:models.value});
        const bar=node("div",right,undefined,"bar");
        btn(bar,"保存",async()=>{if(await run("saveModel",params())){back();notify(tr("模型设置已保存。"))}},"primary");
        btn(bar,"测试连接",()=>run("testModel",params()));
        node("small",right,tr("点保存后，在系统窗口中输入密钥。测试使用已保存的密钥。"));
        btn(right,"清除密钥",()=>run("clearModel",params()),"danger ghost");
    };
    search.oninput=render;
    render();detail();
    list.querySelector(".active")?.scrollIntoView({block:"nearest"});
    search.focus();
}
function items() {
    return [...state.items,
        {id:"tools",name:tr("插件管理"),mode:"plugins",icon:106,summary:tr("查看系统插件，导入或管理自己的插件")},
        {id:"library",name:tr("插件商店"),mode:"store",icon:109,summary:tr("搜索、安装和更新插件")}
    ];
}
async function search(preserve=false) {
    const token = ++searchToken;
    const text = query.value;
    const current=preserve?rows[selected]?.id:null;
    const result = await send("search",{text,page:section==="store"?"store"+storeTab:section});
    if (token !== searchToken || turn || tool || section === "prefs") return;
    if(!Array.isArray(result.ids)){
        rows=[];main.replaceChildren();pager.replaceChildren();
        notify(result.error||tr("未找到插件"),true);
        return;
    }
    const all = section === "store" ? state.store : items();
    const index=new Map(all.map(p=>[p.id,p]));
    rows = result.ids.map(id=>index.get(id)).filter(Boolean);
    if(result.assistant)rows.unshift({assistant:true,manage:result.manageAssistant,icon:109,name:tr(result.manageAssistant?"轻划助手":"执行任务"),summary:tr(result.manageAssistant?"用文字或语音调用工具":"自动选择工具")});
    if (section === "home" && text.trim()) rows.push({...items().find(p=>p.id==="translate"),summary:text,instant:true});
    if(current && index.has(current))selected=Math.max(0,rows.findIndex(p=>p.id===current));
    selected = Math.max(0,Math.min(selected,rows.length-1));
    renderRows();
}
function gridColumns() { return innerWidth <= 530 ? 3 : 4; }
function renderRows() {
    columns = gridColumns();
    const per = size(), page = Math.floor(selected/per), count = Math.ceil(rows.length/per);
    main.className = grid() ? "grid" : "";
    main.replaceChildren(); pager.replaceChildren();
    if (section === "store" && state.offline && !refreshing && state.store.length) notify(tr("离线目录"));
    if (!rows.length) {
        const empty=section==="store" && refreshing?"正在刷新目录…":
            section==="store" && storeTab===3 && !query.value.trim() && !state.offline?"没有可用更新":"未找到插件";
        node("p",main,tr(empty),"muted");
    }
    for (let i=page*per;i<Math.min((page+1)*per,rows.length);i++) {
        const p = rows[i];
        const row = node(grid()?"button":"div",main,undefined,(grid()?"tile":"row")+(selected===i?" current":""));
        row.title = [p.name,p.version,p.summary,p.author,p.permission].filter(Boolean).join("\n");
        row.onclick = ()=>{if (!busy) {selected=i;activate(p)}};
        img(row,p.icon);
        if (grid()) {
            node("span",row,p.name);
            row.draggable = true;
            row.ondragstart = e=>{drag=i;e.dataTransfer.setData("text/plain",p.id)};
            row.ondragend = ()=>{drag=undefined};
            row.ondragover = e=>e.preventDefault();
            row.ondrop = e=>{
                e.preventDefault();
                if (drag===undefined || busy) return;
                const ids=rows.map(x=>x.id);
                ids.splice(i,0,ids.splice(drag,1)[0]);
                selected=i; saveLayout(false,ids);
            };
        } else {
            const info = node("div",row,undefined,"grow");
            node("strong",info,p.name);
            if (p.version) node("span",info,"  "+p.version,"muted");
            node("small",info,p.summary);
            if (section==="store") {
                const scope = p.scope === "AI" ? "AI"
                    : p.scope === "局域网" ? tr("局域网")
                    : p.scope === "组合操作" ? tr("组合操作") : tr("本机");
                node("small", info,[scope,p.author].join(" · "),"scope");
                btn(row,p.status,()=>activate(p),p.status==="打开"?"":"primary").disabled=p.status==="需升级轻划" || (refreshing && p.status!=="打开");
            } else if ("pinned" in p) {
                btn(row,p.pinned?"★":"☆",()=>change("pin",p.id),"ghost",p.pinned?"取消固定":"固定到首页");
                if (!p.system && section==="plugins") {
                    btn(row,"导出",()=>run("export",{id:p.id}));
                    btn(row,"移除",()=>change("remove",p.id),"danger");
                }
            }
        }
    }
    if (count>1) {
        btn(pager,"‹",()=>step(-per),"","上一页").disabled=!page;
        node("span",pager,(page+1)+" / "+count);
        btn(pager,"›",()=>step(per),"","下一页").disabled=page===count-1;
    }
    main.scrollTop=0;
    main.querySelector(".current")?.scrollIntoView({block:"nearest"});
}
function step(n) {
    const next=Math.max(0,Math.min(rows.length-1,selected+n));
    if(next===selected)return;
    const samePage=Math.floor(selected/size())===Math.floor(next/size());
    selected=next;
    if(!samePage)return renderRows();
    main.querySelector(".current")?.classList.remove("current");
    const el=main.children[selected%size()];
    el?.classList.add("current");
    el?.scrollIntoView({block:"nearest"});
}
function activate(p) {
    if (!p || busy) return;
    if (p.status) {
        if(refreshing && p.status!=="打开")return notify(tr("正在刷新目录…"));
        if (p.status==="打开") return activate(items().find(x=>x.id===p.id));
        if (p.status!=="需升级轻划") change("install",p.id);
        return;
    }
    if(p.assistant)return p.manage?run("assistant",{text:query.value}):startTask();
    if (p.id==="tools" || p.id==="library") return navigate(p.mode);
    if(p.mode==="component")return run("component",{id:p.id});
    tool=p;epoch++;searchToken++;
    layout();notify();
    main.className="";main.replaceChildren();
    if (["capture","picker","extract"].includes(p.mode)) return picture(p.mode);
    if (p.mode==="actions") {
        node("div",main,p.permission,"muted");
        for (const op of p.actions) {
            const row=node("div",main,undefined,"bar");
            const button=btn(row,op.title,()=>{
                if(!state.assistant)return notify(tr("无法验证轻划助手，请检查组件是否完整。"));
                if(op.text) {
                    query.value="/ "+op.title+" ";
                    navigate("home",true);
                    query.setSelectionRange(query.value.length,query.value.length);
                    return;
                }
                navigate("home",true);
                startTask(false,"snapling-action/"+op.id);
            });
            button.textContent=button.title=op.title;
            button.setAttribute("aria-label",op.title);
            node("span",row,op.summary,"muted clip");
        }
        const choices=Array.from(main.querySelectorAll("button"));
        choices.forEach((button,index)=>button.addEventListener("keydown",event=>{
            const next={ArrowDown:index+1,ArrowUp:index-1,Home:0,End:choices.length-1}[event.key];
            if(next===undefined)return;
            event.preventDefault();
            choices[(next+choices.length)%choices.length].focus();
        }));
        choices[0]?.focus();
        return;
    }
    if (p.mode==="inventory") return inventory();
    if (p.mode==="lan") return lan();
    if(["find","shots","clips"].includes(p.mode))return shelf(p.mode);
    editor(p);
}
function job(op,data={},quiet=false) {return run("job",{id:tool.id,op,...data},quiet)}
function area(parent,hint,value="") {
    const box=node("textarea",parent);
    box.placeholder=hint;box.value=value;box.setAttribute("aria-label",hint);box.spellcheck=false;
    return box;
}
function output() {
    const result=node("div",main,"","result");
    result.hidden=true;
    const bar=node("div",main,undefined,"bar");
    bar.hidden=true;
    btn(bar,"复制",()=>run("copy",{text:result.textContent}));
    return text=>{result.textContent=text;result.hidden=bar.hidden=!text};
}
function shelf(mode){
    const clips=mode==="clips";
    const hint=tr(clips?"粘贴文字后暂存，最多 20 条，关闭即清空":
        mode==="shots"?"选择截图文件夹，按时间查看 PNG 和 JPEG":"按文件名搜索，空格分词，最多显示最近 100 项");
    node("small",main,hint);
    const input=area(main,hint);
    input.rows=clips?3:1;
    input.style.minHeight=clips?"72px":"40px";
    input.maxLength=clips?8192:512;
    const bar=node("div",main,undefined,"bar");
    const status=node("small",main,clips?"":tr("选择结果后可复制完整路径"));
    const preview=node("div",main,undefined,"shot-preview");
    const list=node("div",main,undefined,"shelf");
    const closePreview=()=>{list.hidden=false;preview.replaceChildren()};
    async function update(op){
        const text=input.value;
        const r=await job(op,{text});
        if(!r)return;
        if(clips && input.value===text)input.value="";
        closePreview();list.replaceChildren();
        status.textContent=[r.folder,r.items.length?String(r.items.length):clips?"":tr("没有匹配项"),
            r.partial?tr("仅显示部分结果"):""].filter(Boolean).join(" · ");
        r.items.forEach((item,index)=>{
            const row=node("div",list,undefined,"row");
            const content=node("div",row,undefined,"grow");
            const title=node("strong",content,clips?item:item.split("/").pop());
            title.title=item;
            if(!clips)node("small",content,item);
            if(mode==="shots")btn(row,"预览图片",async()=>{
                const reply=await job("preview",{index});
                if(!reply)return;
                list.hidden=true;
                const image=node("img",preview);
                image.src="data:image/png;base64,"+reply.png;
                image.alt=title.textContent;
                btn(preview,"返回列表",closePreview).focus();
            });
            btn(row,clips?"复制":"复制路径",()=>run("copy",{text:item}));
            if(!clips)btn(row,"打开目录",()=>job("reveal",{index}));
        });
        if(!clips)submit.disabled=false;
        input.focus();
    }
    btn(bar,clips?"清空":"选择文件夹",()=>update(clips?"clear":"pick"));
    const submit=btn(bar,clips?"暂存":"搜索",()=>update(clips?"add":"search"),"primary");
    submit.disabled=!clips;
    input.onkeydown=e=>{
        if(e.key==="Enter" && !e.isComposing && !e.shiftKey){
            e.preventDefault();
            update(clips?"add":submit.disabled?"pick":"search");
        }
    };
    input.focus();
}
async function editor(p) {
    const mode=p.mode, picking=["pdf","images","rename"].includes(mode);
    node("p",main,p.summary,"muted");
    const value=p.instant?query.value:mode==="rename"?"{n}-{name}":mode==="images"?"1600":"";
    const input=area(main,p.summary,value);
    if (picking || mode==="notes") {input.style.minHeight="42px";input.rows=1}
    const second=mode==="diff"?area(main,tr("新文本")):null;
    const bar=node("div",main,undefined,"bar");
    let jpeg,undo;
    if(mode==="qr")btn(bar,"识别图片",async()=>{
        const result=await job("decode");
        if(!result)return;
        main.querySelector(".png")?.remove();
        input.value=result.text;input.focus();input.select();show(result.text);
    });
    if (picking) btn(bar,"选择文件",async()=>{
        const r=await job("pick");if(r){show(r.text);if(undo)undo.hidden=true}
    });
    if(mode==="qr")input.oninput=()=>{show("");main.querySelector(".png")?.remove()};
    if (mode==="images") jpeg=select(bar,["PNG","JPEG"],1);
    if (mode==="rename") {
        undo=btn(bar,"撤销",async()=>{if(await job("undo")){undo.hidden=true;show("")}});
        undo.hidden=true;
    }
    if (mode==="translate"||mode==="model") {
        node("small",main,state.model || tr("请选择模型"),"grow");
        btn(bar,"模型设置",()=>models({...p,instant:false,initial:input.value}));
    }
    const submit=btn(bar,mode==="translate"?"翻译":mode==="notes"?"保存":"运行",async()=>{
        const text=input.value;
        const r=mode==="translate"?await run("translate",{text}):await job("run",{text,second:second?.value,jpeg:jpeg?.selectedIndex===1});
        if(!r)return;
        if(r.png){displayPng(r.png);return}
        if(undo)undo.hidden=!r.undo;
        show(r.text||"");
    },"primary");
    const show=output();
    input.value=p.initial??value;
    input.focus();
    if(mode==="notes"){
        const r=await job("load");if(r)input.value=r.text;
    }
    input.onkeydown=e=>{
        if(!e.isComposing && e.key==="Enter" && !e.shiftKey && (mode!=="diff"||e.ctrlKey||e.metaKey)){
            e.preventDefault();submit.click();
        }
    };
    if(p.instant)submit.click();
}
function select(parent,labels,index=0) {
    const el=node("select",parent);
    for(const name of labels)node("option",el,name);
    el.selectedIndex=index;
    return el;
}

function displayPng(png) {
    main.querySelector(".png")?.remove();
    const panel=node("div",main,undefined,"png");
    const canvas=node("canvas",panel);
    const ctx=canvas.getContext("2d",{willReadFrequently:true});
    const original=new Image();
    const ready=new Promise(resolve=>original.onload=()=>{
        canvas.width=original.width;canvas.height=original.height;
        ctx.drawImage(original,0,0);
        resolve();
    });
    original.src="data:image/png;base64,"+png;
    const bar=node("div",panel,undefined,"bar");
    const exportImage=async action=>{
        await ready;
        return run(action,{text:canvas.toDataURL("image/png").split(",")[1]});
    };
    btn(bar,"复制图片",()=>exportImage("copyImage"));
    btn(bar,"保存",()=>exportImage("saveImage"));
    return {canvas,ctx,ready,original,bar,exportImage};
}
// Only paint complete row mappings. A mismatched translation remains readable as text.
function overlay(view,reply) {
    const {canvas,ctx,original}=view;
    const lines=reply.text.split("\n");
    const boxes=reply.boxes;
    if (!boxes || lines.length!==boxes.length || lines.some(s=>!s.trim()) ||
        boxes.some(([x,y,r,b])=>x<0||y<0||r>canvas.width||b>canvas.height||r<=x||b<=y)) return false;
    ctx.drawImage(original,0,0);
    const fills=boxes.map(([x,y,r,b])=>{
        const colors=[x,x+Math.floor((r-x)/2),r-1].flatMap(i=>[Math.max(0,y-1),Math.min(canvas.height-1,b)].map(j=>ctx.getImageData(i,j,1,1).data));
        return [0,1,2].map(k=>colors.map(c=>c[k]).sort((a,b)=>a-b)[3]);
    });
    boxes.forEach(([x,y,r,b],i)=>{
        const color=fills[i],h=b-y;
        ctx.fillStyle="rgb("+color.join(",")+")";ctx.fillRect(x,y,r-x,h);
        ctx.fillStyle=color[0]*.299+color[1]*.587+color[2]*.114<136?"white":"#132329";
        ctx.textBaseline="middle";
        ctx.font="500 "+Math.max(1,Math.floor(h*.86))+"px system-ui, sans-serif";
        ctx.fillText(lines[i],x,y+h/2,r-x);
    });
    return true;
}
async function picture(mode,auto=false) {
    const r=await run("capture");
    if(!r){if(!main.children.length)back();return}
    main.replaceChildren();
    const view=displayPng(r.png);
    const {canvas,ctx,ready,original,bar}=view;
    await ready;
    if(!canvas.isConnected)return;
    btn(bar,"重新框选",()=>picture(mode));
    const show=output();
    if(mode==="picker"){
        canvas.style.cursor="crosshair";
        canvas.onclick=e=>{
            const rect=canvas.getBoundingClientRect();
            const rgba=ctx.getImageData(Math.floor((e.clientX-rect.left)*canvas.width/rect.width),Math.floor((e.clientY-rect.top)*canvas.height/rect.height),1,1).data;
            const hex="#"+Array.from(rgba.slice(0,3),n=>n.toString(16).padStart(2,"0")).join("").toUpperCase();
            show(hex);run("copy",{text:hex});
        };
        return;
    }
    let translated;
    const toggle=btn(bar,"原图",()=>{
        if(toggle.textContent===tr("原图")){ctx.drawImage(original,0,0);toggle.textContent=tr("译图")}
        else {overlay(view,translated);toggle.textContent=tr("原图")}
    });
    toggle.hidden=true;
    const read=async action=>{
        const reply=await run(action);
        if(!reply)return;
        show(reply.text);
        if(action==="overlay"){
            translated=reply;
            toggle.textContent=tr("原图");
            toggle.hidden=!overlay(view,reply);
            if(toggle.hidden)notify(tr("无法对齐，已显示文字译文。"));
        }
    };
    btn(bar,"提取文字",()=>read("ocr"));
    btn(bar,"视觉模型",()=>read("vision"));
    btn(bar,"截图翻译",()=>read("overlay"),"primary");
    view.canvas.id="selection";
    if(!state.model)btn(bar,"模型设置",async()=>{if(await run("settings"))layout()});
    if(mode==="extract")read("ocr");
    else if(auto)read("overlay");
}
function inventory() {
    const form=node("div",main,undefined,"form");
    const maps=[];
    const action=node("div",main,undefined,"bar");
    const report=node("div",main);
    const controls=node("div",report,undefined,"bar");
    const filter=node("input",controls,undefined,"grow");
    filter.placeholder=tr("搜索货号");
    const results=node("div",report);
    btn(controls,"复制",()=>job("copy",{query:filter.value}));
    btn(controls,"导出 XLSX",()=>job("export",{query:filter.value}));
    const render=async (page=0,first=false)=>{
        const r=await job(first?"compare":"page",{maps:maps.map(fn=>fn()),query:filter.value,page});
        if(!r)return;
        results.replaceChildren();
        report.hidden=false;
        const nav=node("div",results,undefined,"line");
        node("small",nav,tr("共 {} 项").replace("{}",r.count),"grow");
        if(r.pages>1) {
            btn(nav,"‹",()=>render(page-1),"","上一页").disabled=page===0;
            node("span",nav,(page+1)+" / "+r.pages);
            btn(nav,"›",()=>render(page+1),"","下一页").disabled=page+1===r.pages;
        }
        const table=node("table",node("div",results,undefined,"report"));
        const header=node("tr",table);
        for(const h of ["SKU","原表数量","新表数量","B − A","核对结果","原表行号","新表行号"])node("th",header,tr(h));
        for(const cells of r.rows){
            const row=node("tr",table);
            for(const cell of cells)node("td",row,cell);
        }
        if(first)action.scrollIntoView({block:"start"});
    };
    const compare=btn(action,"开始核对",()=>{filter.value="";render(0,true)},"primary");
    let timer;
    filter.oninput=()=>{clearTimeout(timer);timer=setTimeout(()=>{if(report.isConnected&&!report.hidden)render()},180)};
    for(const side of [0,1]){
        const box=node("div",form);
        node("strong",box,side?"B":"A");
        const input=area(box,tr("粘贴表格"));
        const bar=node("div",box,undefined,"bar");
        const opts=node("div",box);
        const invalidate=()=>{report.hidden=true;compare.disabled=!maps[0]||!maps[1]};
        const load=async (op,index)=>{
            const r=await job(op,{side,index,text:input.value});
            if(!r)return;
            opts.replaceChildren();
            const sheets=select(opts,r.sheets,r.active);
            sheets.hidden=r.sheets.length<2;
            sheets.onchange=()=>load("sheet",sheets.selectedIndex);
            node("small",opts,tr("表头行"));
            const header=node("input",opts);
            header.type="number"; header.min=0;header.max=r.count;header.value=(r.header??-1)+1;
            node("small",opts,"SKU");
            const sku=select(opts,r.cols,r.sku??0);
            node("small",opts,tr("数量"));
            const qty=select(opts,r.cols,r.qty??1);
            header.oninput=sku.onchange=qty.onchange=invalidate;
            maps[side]=()=>({header:+header.value?+header.value-1:null,sku:sku.selectedIndex,qty:qty.selectedIndex});
            input.hidden=true;
            invalidate();
        };
        input.oninput=()=>{maps[side]=null;opts.replaceChildren();invalidate()};
        btn(bar,"打开库存表",()=>load("load"));
        btn(bar,"粘贴表格",()=>{if(input.hidden){input.hidden=false;input.focus()}else load("paste")});
        invalidate();
    }
}
function lan() {
    const content=node("div",main);
    let last="";
    const tick=async (op="poll",data={})=>{
        clearTimeout(poll);
        const current=epoch;
        const r=await job(op,data,op==="poll");
        if(epoch!==current)return;
        if(!r && op==="poll" && !busy)return;
        const s=r?.lan;
        if(s && JSON.stringify(s)!==last){
            last=JSON.stringify(s);
            content.replaceChildren();
            const bar=node("div",content,undefined,"bar");
            if(!s.active){
                const networks=select(bar,s.interfaces.map(n=>n.name+"   "+n.ip));
                btn(bar,"开始共享",()=>tick("start",{ip:s.interfaces[networks.selectedIndex].ip}),"primary").disabled=!s.interfaces.length;
                node("p",content,tr("同一网络中获得链接的人可收发文件，30 分钟后自动关闭。"),"muted");
            } else {
                btn(bar,"发送文件",()=>tick("send"),"primary");
                btn(bar,"复制链接",()=>run("copy",{text:s.url}));
                btn(bar,"结束共享",()=>tick("stop"),"danger");
                const canvas=node("canvas",content);
                canvas.width=canvas.height=(s.qr.length+8)*4;
                const ctx=canvas.getContext("2d");
                ctx.fillStyle="#fff";ctx.fillRect(0,0,canvas.width,canvas.height);
                ctx.fillStyle="#111";
                s.qr.forEach((line,y)=>Array.from(line,(bit,x)=>{if(bit==="1")ctx.fillRect(16+4*x,16+4*y,4,4)}));
                node("small",content,s.url);
                for(const f of s.files){
                    const line=node("div",content,undefined,"bar");
                    node("span",line,f.name+"  ·  "+Math.ceil(f.size/1024)+" KB","grow clip");
                    btn(line,"保存",()=>tick("save",{file:f.id}));
                    btn(line,"移除",()=>tick("remove",{file:f.id}));
                }
            }
        }
        poll=setTimeout(()=>tick(),s?850:170);
    };
    tick();
}
let scheduledSearch;
function onQuery(){
    if(turn){cancelTask(false);layout();notify()}
    if(composing)return;
    selected=0;
    const token=++searchToken;
    clearTimeout(scheduledSearch);
    scheduledSearch=setTimeout(()=>{scheduledSearch=0;if(token===searchToken)search()},0);
}
query.addEventListener("compositionstart",()=>{composing=true;clearTimeout(scheduledSearch);scheduledSearch=0;searchToken++});
query.addEventListener("compositionend",()=>{composing=false;onQuery()});
query.oninput=onQuery;
document.addEventListener("keydown",async e=>{
    if(e.isComposing || composing)return;
    // Holding Enter to finish voice must not submit the transcript on repeat.
    if(e.repeat && (e.key==="Enter" || e.key==="Escape")){
        e.preventDefault();
        return;
    }
    if(busy)return;
    if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==="m"&&!tool&&section==="home"&&state.assistant){
        e.preventDefault();
        if(e.repeat)return;
        if(turn?.retry)retryVoice();
        else if(turn)finishVoice();
        else startTask(true);
        return;
    }
    if(turn){
        if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==="j"&&turn.reuse){
            e.preventDefault();
            if(!e.repeat)turn.reuse();
            return;
        }
        if(e.key==="Escape"){e.preventDefault();cancelTask()}
        if(e.key==="Enter"&&e.target===query){
            e.preventDefault();
            if(turn.voice || (turn.dictation && !turn.done)){
                finishVoice();
                return;
            }
            if((e.ctrlKey||e.metaKey) && !e.shiftKey && query.value.trim()){
                cancelTask(false);activate({...state.items[0],instant:true});
            }else if(!e.repeat)finishVoice();
        }
        return;
    }
    if(e.key==="Escape"){
        if(tool)back();
        else if(section!=="home" || query.value)navigate("home");
        else send("quit");
        return;
    }
    if((e.ctrlKey||e.metaKey) && e.key.toLowerCase()==="i" && !tool && section==="plugins"){e.preventDefault();change("import");return}
    if(e.key==="F2" && !tool){e.preventDefault();if(await run("language"))navigate(section);return}
    if(tool || section==="prefs"){
        if($("selection")){
            const key={t:"截图翻译",s:"保存",Enter:"复制图片"}[e.key];
            if(key)Array.from(main.querySelectorAll("button")).find(b=>b.textContent===tr(key))?.click();
        }
        return;
    }
    if(e.target.tagName==="SELECT" || (e.target.tagName==="BUTTON" && ["Enter"," "].includes(e.key)))return;
    const vertical=grid()?columns:1;
    const moves={ArrowDown:vertical,ArrowUp:-vertical,PageDown:size(),PageUp:-size()};
    if(grid()){moves.ArrowLeft=-1;moves.ArrowRight=1}
    if(e.key in moves){e.preventDefault();step(moves[e.key]);query.focus();return}
    if(e.key==="F5" && section==="store"){e.preventDefault();refresh()}
    if(e.key==="F1" && rows[selected]){
        e.preventDefault();
        const p=rows[selected];
        notify([p.name,p.version,p.author,p.summary,p.permission].filter(Boolean).join("  ·  "));
    }
    if((e.ctrlKey||e.metaKey) && e.key.toLowerCase()==="d"){
        e.preventDefault();
        const p=state.items.find(p=>p.id===rows[selected]?.id);
        if(p && "pinned" in p)change("pin",p.id);
    }
    if(e.key==="Enter" && e.target===query){
        e.preventDefault();
        const token=searchToken;
        const typed=query.value;
        if(e.shiftKey && (e.ctrlKey||e.metaKey) && section==="home" && state.assistant)return typed.trim()?startTask():run("assistant",{text:""});
        if(typed.trim() && section==="home" && (e.ctrlKey||e.metaKey))return activate({...state.items[0],instant:true});
        if(pending.size || scheduledSearch){clearTimeout(scheduledSearch);scheduledSearch=0;await search();if(query.value!==typed||searchToken!==token+1)return}
        activate(rows[selected]);
    }
});
window.onresize=()=>{if(state && !turn && !tool && section==="home" && grid() && columns!==gridColumns())renderRows()};
send("ready").then(r=>{
    state=r.state;icons=r.icons;$("brand").src=icons.brand;
    if(r.handoff && items().some(p=>p.id===r.handoff)){
        activate(items().find(p=>p.id===r.handoff));
    }else if(r.selection?.trim()){
        activate({...state.items[0],instant:true,initial:r.selection});
    }else if(["--snip","--capture"].includes(r.option)){
        tool=state.items[1];epoch++;searchToken++;layout();
        picture("capture",r.option==="--capture");
    }else{
        navigate(r.option==="--store"?"store":r.option==="--plugins"?"plugins":"home");
    }
});
