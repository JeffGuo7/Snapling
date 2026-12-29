const id = name => document.getElementById(name);
const primary = id("desktop-primary");
const platform = navigator.userAgentData?.platform || navigator.platform || "";
const desktop = /^Mac/.test(platform) && navigator.maxTouchPoints < 2 ? "macos" :
  /^Linux/.test(platform) && !/Android|CrOS/.test(navigator.userAgent) ? "linux" : "";
if (primary && desktop && id(desktop)) {
  primary.href = "#" + desktop;
  id("desktop-version").textContent = id(desktop).querySelector("h3").textContent;
  primary.textContent = desktop === "macos" ? primary.dataset.mac : primary.dataset.linux;
  const alternate = id("desktop-guide").querySelector('a[href="#' + desktop + '"]');
  alternate.href = "#start";
  alternate.textContent = "Windows";
}
function showInstallHelp() {
  if (location.hash === "#install-help" && id("install-help")) id("install-help").open = true;
}
showInstallHelp();
window.addEventListener("hashchange", showInstallHelp);
const reduced = matchMedia("(prefers-reduced-motion: reduce)");

function menus() {
  for (const menu of document.querySelectorAll(".dropdown")) {
    const trigger = menu.querySelector("summary");
    const close = () => { menu.open = false; };
    menu.addEventListener("toggle", () => {
      if (!menu.open || menu.id !== "language") return;
      for (const link of menu.querySelectorAll("a")) link.hash = location.hash;
    });
    menu.addEventListener("click", event => {
      if (event.target.closest("a")) close();
    });
    document.addEventListener("pointerdown", event => {
      if (!menu.contains(event.target)) close();
    });
    menu.addEventListener("focusout", event => {
      if (event.relatedTarget && !menu.contains(event.relatedTarget)) close();
    });
    menu.addEventListener("keydown", event => {
      if (event.key !== "Escape") return;
      close();
      trigger.focus();
    });
  }
}

function selection() {
  const phrase = id("phrase");
  const card = id("card");
  const answer = id("answer");
  const samples = [...id("examples").content.children];
  const source = id("phrase-text");
  const languages = [source.lang, document.documentElement.lang];
  const names = [id("from").textContent, id("to").textContent];
  let effects = [];
  let reversed = false;
  let current = 0;
  let timer;
  phrase.disabled = id("direction").disabled = false;
  id("direction").onclick = () => {
    reversed = !reversed;
    id("from").textContent = names[Number(reversed)];
    id("to").textContent = names[Number(!reversed)];
    replay();
  };
  card.addEventListener("animationend", () => card.classList.remove("arriving"), {once:true});

  function show(visible) {
    card.classList.remove("arriving");
    phrase.setAttribute("aria-expanded", String(visible));
    card.hidden = !visible;
    id("reopen").hidden = visible;
  }
  function resetCopy() {
    clearTimeout(timer);
    id("copy-status").textContent = "";
    id("copy").classList.remove("done");
  }
  function replay() {
    resetCopy();
    const sample = samples[current];
    source.lang = languages[Number(reversed)];
    answer.lang = languages[Number(!reversed)];
    source.textContent = reversed ? sample.textContent : sample.dataset.source;
    answer.textContent = reversed ? sample.dataset.source : sample.textContent;
    show(true);
    effects.forEach(effect => effect.cancel());
    effects = [];
    if (!reduced.matches) {
      effects.push(card.animate([{opacity:0, transform:"translateY(9px)"}, {opacity:1, transform:"none"}],
        {duration:220, delay:130, fill:"backwards", easing:"ease-out"}));
      effects.push(phrase.querySelector(".pointer").animate([{right:"95%"}, {right:"-1em"}],
        {duration:210, easing:"ease-out"}));
      effects.push(phrase.querySelector("mark").animate([{backgroundSize:"0% 100%"}, {backgroundSize:"100% 100%"}],
        {duration:210, easing:"ease-out"}));
    }
  }
  phrase.onclick = replay;
  id("gesture").onclick = () => {
    replay();
    phrase.focus({preventScroll:true});
  };
  id("again").onclick = () => {
    current = (current + 1) % samples.length;
    replay();
  };
  id("dismiss").onclick = () => {
    resetCopy();
    show(false);
    phrase.focus({preventScroll:true});
  };
  id("reopen").onclick = () => {
    replay();
    phrase.focus({preventScroll:true});
  };
  // Scope middle-click to this example. Leave normal browser and link gestures alone.
  for (const target of [phrase, id("gesture"), id("reopen")]) {
    target.addEventListener("mousedown", e => {
      if (e.button === 1) e.preventDefault();
    });
    target.addEventListener("auxclick", e => {
      if (e.button !== 1) return;
      e.preventDefault();
      replay();
      phrase.focus({preventScroll:true});
    });
  }

  function size(value) {
    answer.style.fontSize = value / 14 + "rem";
    id("size").textContent = String(value);
    id("smaller").disabled = value <= 14;
    id("larger").disabled = value >= 26;
  }
  id("smaller").onclick = () => size(Number(id("size").textContent) - 2);
  id("larger").onclick = () => size(Number(id("size").textContent) + 2);
  id("reset").onclick = () => size(18);

  id("copy").onclick = async () => {
    resetCopy();
    const button = id("copy");
    const value = answer.textContent;
    try {
      await navigator.clipboard.writeText(value);
      if (answer.textContent !== value || card.hidden) return;
      button.classList.add("done");
      id("copy-status").textContent = button.dataset.success;
    } catch {
      if (answer.textContent !== value || card.hidden) return;
      const range = document.createRange();
      range.selectNodeContents(answer);
      getSelection().removeAllRanges();
      getSelection().addRange(range);
      id("copy-status").textContent = button.dataset.fallback;
    }
    timer = setTimeout(resetCopy, 2400);
  };
}

function capture() {
  const ticket = id("ticket");
  const swap = id("swap");
  const range = id("compare");
  const holder = ticket.closest(".ticket-holder");
  const original = ticket.querySelector(".original");
  const translated = ticket.querySelector(".translated");
  ticket.disabled = false;
  let start;
  let suppressClick = false;
  let lastSide;
  let bounds;

  function change(value, dragging = false) {
    const amount = Math.min(100, Math.max(0, Math.round(value)));
    range.value = String(amount);
    holder.style.setProperty("--progress", amount + "%");
    holder.classList.toggle("scrubbing", dragging);
    ticket.classList.toggle("show-translation", amount === 100);
    ticket.classList.toggle("between", amount > 0 && amount < 100);
    // For a partial reveal, announce the side with the most readable area.
    const showing = amount >= 50;
    range.setAttribute("aria-valuetext", id("result-view").textContent + " " + amount + "%");
    if (lastSide === showing) return;
    lastSide = showing;
    const label = showing ? swap.dataset.hide : swap.dataset.show;
    swap.querySelector("span").textContent = label;
    ticket.title = id("ticket-action").textContent = label;
    original.setAttribute("aria-hidden", String(showing));
    translated.setAttribute("aria-hidden", String(!showing));
    const side = showing ? translated : original;
    const reading = [...side.querySelectorAll("strong, .info > span")].map(cell => cell.textContent).join(" · ");
    id("ticket-status").textContent = reading;
  }
  const toggle = () => change(Number(range.value) >= 50 ? 0 : 100);
  id("source-view").onclick = () => change(0);
  id("result-view").onclick = () => change(100);
  range.oninput = () => change(Number(range.value), true);
  range.onchange = () => holder.classList.remove("scrubbing");
  swap.onclick = toggle;
  ticket.onclick = event => {
    if (!suppressClick || !event.detail) toggle();
    suppressClick = false;
  };
  ticket.onpointerdown = event => {
    if (event.button !== 0 || !event.isPrimary) return;
    start = event.clientX;
    bounds = ticket.getBoundingClientRect();
    suppressClick = false;
    ticket.setPointerCapture(event.pointerId);
  };
  ticket.onpointermove = event => {
    if (start == null || !ticket.hasPointerCapture(event.pointerId)) return;
    if (!suppressClick && Math.abs(event.clientX - start) < 5) return;
    suppressClick = true;
    change((event.clientX - bounds.left) / bounds.width * 100, true);
  };
  ticket.onpointercancel = ticket.onlostpointercapture = () => {
    start = bounds = undefined;
    holder.classList.remove("scrubbing");
  };
  id("capture").addEventListener("keydown", event => {
    if (!event.altKey && !event.ctrlKey && !event.metaKey && !event.repeat && !event.isComposing &&
        event.key.toLowerCase() === "t") toggle();
  });
  change(0);
}

function share() {
  const status = id("share-status");
  const fallback = id("manual-url");
  let timer;
  let request = 0;
  async function copy(button, text) {
    const current = ++request;
    clearTimeout(timer);
    fallback.hidden = true;
    try {
      await navigator.clipboard.writeText(text);
      if (request !== current) return;
      status.textContent = button.dataset.success;
      timer = setTimeout(() => { status.textContent = ""; }, 3200);
    } catch {
      if (request !== current) return;
      status.textContent = status.dataset.fallback;
      fallback.hidden = false;
      fallback.value = text;
      fallback.setAttribute("aria-label", button.textContent.trim());
      fallback.focus();
      fallback.select();
    }
  }
  const page = id("copy-page"), hash = id("copy-hash");
  page.onclick = () => copy(page, document.querySelector('link[rel="canonical"]').href + "#start");
  hash.onclick = () => copy(hash, id("checksum").textContent);
}

function contact() {
  const button = id("copy-email");
  const email = id("email");
  const status = id("email-status");
  let timer;
  button.onclick = async () => {
    try {
      await navigator.clipboard.writeText(email.textContent);
      status.textContent = button.dataset.success;
    } catch {
      const range = document.createRange();
      range.selectNodeContents(email);
      const selection = window.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      status.textContent = button.dataset.fallback;
    }
    clearTimeout(timer);
    timer = setTimeout(() => { status.textContent = ""; }, 3200);
  };
}

function launcher() {
  const search = id("query");
  const rows = [...id("featured").children];
  const fullSearch = id("empty").querySelector("a");
  const catalog = fullSearch.href;
  const normalize = term => term.normalize("NFKC").toLowerCase().trim();
  function find() {
    const query = normalize(search.value);
    const terms = query.split(/\s+/);
    rows.forEach(row => {
      const index = normalize(row.dataset.words);
      row.hidden = !terms.every(word => index.includes(word));
    });
    id("empty").hidden = rows.some(row => !row.hidden);
    // Only a deliberate click passes this query to the catalog. Fragments
    // stay in the browser and are not part of the request to the server.
    fullSearch.href = id("empty").hidden ? catalog : catalog + "#" + new URLSearchParams({q:search.value.trim()});
    id("clear").hidden = !search.value;
  }
  function clear() {
    search.value = "";
    find();
    search.focus({preventScroll:true});
  }
  id("clear").onclick = clear;
  search.oninput = find;
  search.closest(".launcher").addEventListener("keydown", event => {
    if (event.isComposing || event.altKey || event.ctrlKey || event.metaKey) return;
    const links = rows.filter(row => !row.hidden).map(row => row.firstElementChild);
    if (!links.length) links.push(fullSearch);
    if (event.key === "Escape") clear();
    if (event.key === "Enter" && event.target === search) {
      event.preventDefault();
      if (id("empty").hidden) links[0].click();
      else fullSearch.focus();
    }
    if (!["ArrowUp", "ArrowDown"].includes(event.key)) return;
    event.preventDefault();
    const item = links.indexOf(event.target);
    const to = event.key === "ArrowDown" ? item + 1 : (item < 0 ? links.length : item) - 1;
    (links[to] || search).focus();
  });
  find();
}

function film() {
  const dialog = id("player");
  if (!dialog.showModal) return;
  const video = dialog.querySelector("video");
  const trigger = id("film");
  const url = trigger.href;
  const quality = id("film-quality");
  // A cache hit says little about bandwidth. Only use the timing of a real
  // artwork download. No extra request or persistent speed measurement.
  function preferLite() {
    const link = navigator.connection;
    if (matchMedia("(max-width: 600px)").matches || link?.saveData || link?.downlink < 1.6) return true;
    const cover = performance.getEntriesByName(document.querySelector(".scenery").currentSrc, "resource")[0];
    return cover?.transferSize > 0 && cover.duration > 0 && cover.transferSize / cover.duration < 200;
  }
  let chosen = false;
  const source = () => quality.value === "lite" ? video.dataset.lite : url;
  const status = id("film-status");
  const retry = id("film-retry");
  const caption = status.textContent;
  let pending, slow, jumpTimer, target = 0;
  // Some range requests hang without an error when a viewer skips ahead.
  // Retry that chapter once after a gap in progress. A manual seek, pause,
  // close or quality change cancels recovery. Never retry the retry itself.
  let watchedChapter, seekTimer;
  function stopWatching() {
    clearTimeout(seekTimer);
    watchedChapter = undefined;
  }
  function watchChapter(at) {
    stopWatching();
    watchedChapter = at;
    seekTimer = setTimeout(() => {
      stopWatching();
      if (!dialog.open || returning || document.hidden || video.paused || video.error ||
          !video.seeking || Math.abs(video.currentTime - at) > .3) return;
      reload(true);
    }, 5000);
  }
  function cancelJump() {
    clearTimeout(jumpTimer);
    target = 0;
  }
  function ready() {
    clearTimeout(pending);
    clearTimeout(slow);
    pending = slow = undefined;
    if (status.textContent !== caption) status.textContent = caption;
    retry.hidden = true;
  }
  function waiting() {
    return dialog.open && !video.error && (!video.readyState || video.seeking || (!video.paused && video.readyState < 3));
  }
  function buffering() {
    if (pending !== undefined) return;
    pending = setTimeout(() => {
      if (waiting()) status.textContent = status.dataset.progress;
    }, 1200);
    // Slow connections can trickle data without firing "stalled". Leave
    // the download running and let the viewer decide whether to retry.
    slow = setTimeout(() => {
      if (waiting()) retry.hidden = false;
    }, 8000);
  }
  video.addEventListener("loadstart", buffering);
  video.addEventListener("waiting", buffering);
  video.addEventListener("play", cancelJump);
  video.addEventListener("seeking", () => {
    cancelJump();
    buffering();
  });
  video.addEventListener("stalled", () => {
    if (target) return jump(target);
    if (waiting()) retry.hidden = false;
  });
  video.addEventListener("loadedmetadata", () => { if (video.paused && !target && !video.seeking) ready(); });
  video.addEventListener("playing", ready);
  video.addEventListener("pause", () => { if (!video.error && !target && !video.seeking && video.readyState) ready(); });
  video.addEventListener("error", () => {
    if (!dialog.open || !video.error) return;
    cancelJump();
    ready();
    status.textContent = status.dataset.error;
    retry.hidden = false;
  });
  function display(play) {
    if (!dialog.open) {
      video.poster = video.dataset.poster;
      video.preload = "metadata";
      if (!chosen) quality.value = preferLite() ? "lite" : "hd";
      video.src = source();
      dialog.showModal();
    }
    if (play) video.play().catch(() => { /* The native play button remains available. */ });
  }
  function reload(play) {
    stopWatching();
    const at = target || video.currentTime;
    play = play || !!target;
    cancelJump();
    ready();
    video.src = source();
    if (at > 0) video.currentTime = at;
    display(play);
  }
  quality.onchange = () => {
    chosen = true;
    reload(!video.paused || !!video.error);
  };
  retry.onclick = () => {
    reload(true);
    video.focus();
  };
  let returning = false;
  function sync() {
    returning = false;
    if (location.hash === "#film") display(false);
    else if (dialog.open) dialog.close();
  }
  function close() {
    if (!dialog.open || returning) return;
    stopWatching();
    if (history.state?.snaplingFilm) {
      // Let hashchange close the dialog after the browser restores the old
      // fragment. Otherwise that fragment can steal focus back from the trigger.
      returning = true;
      history.back();
      return;
    }
    if (location.hash === "#film") history.replaceState(null, "", location.pathname + location.search);
    dialog.close();
  }
  trigger.addEventListener("click", e => {
    if (e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
    e.preventDefault();
    if (location.hash !== "#film") history.pushState({snaplingFilm:true}, "", "#film");
    display(true);
  });
  dialog.addEventListener("cancel", event => {
    event.preventDefault();
    close();
  });
  dialog.addEventListener("click", e => {
    if (e.target === dialog) close();
  });
  dialog.addEventListener("close", () => {
    if (dialog.open) return;
    stopWatching();
    cancelJump();
    ready();
    video.pause();
    video.removeAttribute("src");
    video.load();
    trigger.focus({preventScroll:true});
  });
  id("stop").onclick = close;
  const chapters = [...dialog.querySelectorAll("[data-time]")];
  function highlight() {
    const active = chapters.filter(button => Number(button.dataset.time) <= (target || video.currentTime)).pop();
    if (!active || active.hasAttribute("aria-current")) return;
    for (const button of chapters) button.removeAttribute("aria-current");
    active.setAttribute("aria-current", "true");
  }
  video.addEventListener("timeupdate", highlight);
  for (const name of ["playing", "seeked", "pause", "error"]) {
    video.addEventListener(name, stopWatching);
  }
  video.addEventListener("seeked", () => {
    highlight();
    if (!video.error && (video.paused || video.readyState >= 3)) ready();
  });
  function jump(at) {
    cancelJump();
    if (!dialog.open) return;
    video.currentTime = at;
    display(true);
    if (at > 0) watchChapter(at);
  }
  video.addEventListener("progress", () => {
    if (watchedChapter !== undefined && video.seeking) watchChapter(watchedChapter);
    if (target && video.buffered.length && video.buffered.end(0) >= target + .3) jump(target);
  });
  highlight();
  for (const button of chapters) {
    button.onclick = () => {
      stopWatching();
      const at = Number(button.dataset.time);
      const ranges = video.buffered;
      // Keep a running download if the next chapter is just beyond its end.
      // Canceling it to request an overlapping range can stall on slow links.
      const ahead = ranges.length === 1 ? at - ranges.end(0) : 0;
      if ((video.paused && !target) || video.seeking || ahead <= 0 || ahead > 7) return jump(at);
      cancelJump();
      target = at;
      video.pause();
      video.preload = "auto";
      status.textContent = status.dataset.progress;
      highlight();
      jumpTimer = setTimeout(() => jump(at), 6000);
    };
  }
  addEventListener("hashchange", sync);
  sync();
}

menus();
share();
contact();
selection();
capture();
launcher();
film();
document.documentElement.classList.remove("no-js");
