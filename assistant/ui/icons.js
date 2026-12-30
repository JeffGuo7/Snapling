const paths = {
  ranking: 'M4 6h16M4 12h11M4 18h6M4 5v2M4 11v2M4 17v2',
  package: 'm3 7 9-4 9 4v10l-9 4-9-4V7Zm0 0 9 4 9-4m-9 4v10M7.5 5l9 4v4',
  clip: 'M9 8h10a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1V9a1 1 0 0 1 1-1Zm7-3V4a1 1 0 0 0-1-1H4a1 1 0 0 0-1 1v11a1 1 0 0 0 1 1h1',

  lookup:
    'M3 5h7v5H3zM14 14h7v5h-7zM14 7.5h4a1 1 0 0 1 1 1v2m-2-2 2 2 2-2M10 16.5H6a1 1 0 0 1-1-1v-2m-2 2 2-2 2 2',
  sheet: 'M6 3h12a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2ZM4 9h16M4 15h16M10 9v12',
  folder:
    'M3 10V6a2 2 0 0 1 2-2h5l3 3h6a2 2 0 0 1 2 2v2M3 11h17a1 1 0 0 1 1 1.2l-1.2 6a2 2 0 0 1-2 1.8H5a2 2 0 0 1-2-1.8L2 12a1 1 0 0 1 1-1Z',
  paste:
    'M8 5H6a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-2M9 3h6a1 1 0 0 1 1 1v3H8V4a1 1 0 0 1 1-1ZM8 12h8M8 16h5',
  down: 'm7.5 10 4.5 4.5 4.5-4.5',
  left: 'm14 6-6 6 6 6',
  right: 'm10 6 6 6-6 6',
  undo: 'm8 5-5 5 5 5M4 10h10c4 0 6.5 2.7 6.5 6.5V19',
  redo: 'm16 5 5 5-5 5M20 10H10c-4 0-6.5 2.7-6.5 6.5V19',
  pin: 'M8 3h8m-7 0v6l-4 5v1h14v-1l-4-5V3M12 15v6',
  save: 'M12 3v12m-5-5 5 5 5-5M4 15v4a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-4',
  more: 'M5 11.3a.7.7 0 1 0 0 1.4.7.7 0 0 0 0-1.4ZM12 11.3a.7.7 0 1 0 0 1.4.7.7 0 0 0 0-1.4ZM19 11.3a.7.7 0 1 0 0 1.4.7.7 0 0 0 0-1.4Z',
  check: 'm4.5 12.5 5 5 10-11',
  x: 'm6 6 12 12M18 6 6 18',
  play: 'M7 4.5 19 12 7 19.5Z',
  mic: 'M9 6a3 3 0 1 1 6 0v6a3 3 0 1 1-6 0ZM5 11v1a7 7 0 0 0 14 0v-1M12 19v2',
  send: 'M12 20V5m-7 7 7-7 7 7',
  stop: 'M6 6h12v12H6z',
  sliders: 'M3 7h4m4 0h10M3 17h10m4 0h4M7 4v6m10 4v6',
  local: 'M12 2.5 20 6v5c0 5-4.5 9-8 10.5C8.5 20 4 16 4 11V6zM9 12l2 2 4-5',
  online:
    'M12 4c1.1 6 2.6 7.5 8 8.5-5.4 1.2-7 3-8 8.5-1-5.5-2.6-7.3-8-8.5C9.4 11.5 10.9 10 12 4ZM19 2v5m-2.5-2.5h5',
  language: 'M3 5h11M8 3v2m4 0c-.5 5-4 10-9 12m2-8c1.5 2.5 3.3 4.5 6 6m1 6 5-13 5 13m-8.5-4h7',
  help: 'M12 21a9 9 0 1 0 0-18 9 9 0 1 0 0 18ZM9 9a3 3 0 1 1 4.5 2.6C12.2 12.3 12 13 12 14M12 17v.1',
  info: 'M12 21a9 9 0 1 0 0-18 9 9 0 1 0 0 18ZM12 11v5M12 7.5v.3',
  extension:
    'M4 9V5a1 1 0 0 1 1-1h4a3 3 0 0 1 6 0h4a1 1 0 0 1 1 1v4a3 3 0 0 0 0 6v4a1 1 0 0 1-1 1h-4a3 3 0 0 0-6 0H5a1 1 0 0 1-1-1v-4a3 3 0 0 0 0-6Z',
  formula: 'M4 20h1c2 0 3-1 3.4-4L10 7c.5-2.8 1.4-3.5 4.8-3.3M5 10h8m1 3 6 7m0-7-6 7',
  trim: 'M4 5v14m16-14v14M8 9h8m-8 6h6',
  fill: 'M4 4h16v16H4zM4 12h16M12 4v16m3-4 1 1 2-2',
  change: 'M3 8h17m-4-4 4 4-4 4m5 4H4l4 4m-4-4 4-4',
  duplicates: 'M10 9h10v12H10zM14 5V3H4v12h2m7-1 1.5 1.5L17 13',
  table: 'M4 4h16v16H4zM4 10h16M10 10v10m5-6 2 2-2 2',
  clock: 'M12 21a9 9 0 1 0 0-18 9 9 0 1 0 0 18Zm0-14v5l3 2',
  edit: 'M4 20l4.5-1 12-12-3.5-3.5-12 12ZM14 6.5l3.5 3.5',
  add: 'M12 5v14M5 12h14',
  locked: 'M6 10h12a1 1 0 0 1 1 1v9H5v-9a1 1 0 0 1 1-1Zm2 0V7a4 4 0 0 1 8 0v3m-4 4v2',
  warn: 'M12 3 22 20H2ZM12 9v5m0 3v.2',
  expand: 'M14 3h7v7m0-7L10 14M9 5H4v15h15v-5',
  compare: 'M4 4h6v16H4zM14 4h6v16h-6z',
};
function icon(key) {
  const ns = 'http://www.w3.org/2000/svg',
    node = document.createElementNS(ns, 'svg');
  node.setAttribute('viewBox', '0 0 24 24');
  node.setAttribute('aria-hidden', 'true');
  node.setAttribute('class', 'iconSvg');
  const path = document.createElementNS(ns, 'path');
  path.setAttribute('d', paths[key] || paths.info);
  node.append(path);
  return node;
}
document.querySelectorAll('[data-i]').forEach((el) => el.replaceChildren(icon(el.dataset.i)));
