const id = name => document.getElementById(name);
const reduced = matchMedia("(prefers-reduced-motion: reduce)");

function languageMenu() {
  const menu = id("language");
  // Use real links, including when JavaScript is disabled.
  menu.addEventListener("toggle", () => {
    if (menu.open) for (const link of menu.querySelectorAll("a")) link.hash = location.hash;
  });
  document.addEventListener("pointerdown", event => {
    if (!menu.contains(event.target)) menu.open = false;
  });
  menu.addEventListener("focusout", event => {
    if (event.relatedTarget && !menu.contains(event.relatedTarget)) menu.open = false;
  });
  menu.addEventListener("keydown", event => {
    if (event.key === "Escape") {
      menu.open = false;
      menu.querySelector("summary").focus();
    }
  });
}

function selection() {
  const phrase = id("phrase");
  const card = id("card");
  const answer = id("answer");
  const samples = [...id("examples").content.children];
  let current = 0;
  let timer;
  phrase.disabled = false;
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
    id("phrase-text").textContent = sample.dataset.source;
    answer.textContent = sample.textContent;
    show(true);
    if (!reduced.matches) {
      card.animate([{opacity:0, transform:"translateY(9px)"}, {opacity:1, transform:"none"}],
        {duration:220, delay:130, fill:"backwards", easing:"ease-out"});
      phrase.querySelector(".pointer").animate([{right:"95%"}, {right:"-1em"}],
        {duration:210, easing:"ease-out"});
      phrase.querySelector("mark").animate([{backgroundSize:"0% 100%"}, {backgroundSize:"100% 100%"}],
        {duration:210, easing:"ease-out"});
    }
  }
  phrase.onclick = replay;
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
  for (const target of [phrase, id("reopen")]) {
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
  ticket.disabled = false;
  function change() {
    const translated = ticket.classList.toggle("show-translation");
    const label = translated ? swap.dataset.hide : swap.dataset.show;
    swap.querySelector("span").textContent = label;
    ticket.title = id("ticket-action").textContent = label;
    ticket.querySelector(".original").setAttribute("aria-hidden", String(translated));
    ticket.querySelector(".translated").setAttribute("aria-hidden", String(!translated));
    const side = ticket.querySelector(translated ? ".translated" : ".original");
    id("ticket-status").textContent = [...side.querySelectorAll("strong, .info > span")]
      .map(cell => cell.textContent).join(" · ");
  }
  ticket.onclick = swap.onclick = change;
  id("capture").addEventListener("keydown", event => {
    if (!event.altKey && !event.ctrlKey && !event.metaKey && !event.repeat &&
        event.key.toLowerCase() === "t") change();
  });
}

function launcher() {
  const search = id("query");
  const rows = [...id("featured").children];
  const normalize = term => term.normalize("NFKC").toLowerCase().trim();
  function find() {
    const query = normalize(search.value);
    const terms = query.split(/\s+/);
    rows.forEach(row => {
      const index = normalize(row.dataset.words);
      row.hidden = !terms.every(word => index.includes(word));
    });
    id("empty").hidden = rows.some(row => !row.hidden);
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
    if (event.key === "Escape") clear();
    if (event.key === "Enter" && event.target === search) links[0]?.click();
    if (!links.length || !["ArrowUp", "ArrowDown"].includes(event.key)) return;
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
  function display(play) {
    if (!dialog.open) {
      video.poster = video.dataset.poster;
      video.preload = "metadata";
      video.src = url;
      dialog.showModal();
    }
    if (play) video.play().catch(() => { /* The native play button remains available. */ });
  }
  function sync() {
    if (location.hash === "#film") display(false);
    else if (dialog.open) dialog.close();
  }
  function close() {
    if (!dialog.open) return;
    dialog.close();
    if (history.state?.snaplingFilm) history.back();
    else if (location.hash === "#film") history.replaceState(null, "", location.pathname + location.search);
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
    video.pause();
    video.removeAttribute("src");
    video.load();
    trigger.focus({preventScroll:true});
  });
  id("stop").onclick = close;
  dialog.querySelectorAll("[data-time]").forEach(button => {
    button.addEventListener("click", () => {
      video.currentTime = Number(button.dataset.time);
      display(true);
    });
  });
  addEventListener("hashchange", sync);
  sync();
}

languageMenu();
selection();
capture();
launcher();
film();
document.documentElement.classList.remove("no-js");
