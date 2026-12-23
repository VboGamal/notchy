// my version: finds anything cut off in the open island (run in the page, e.g. through cdp.mjs):
// for each tab, the elements that reach past the island's inner edge (16 px from the bottom and
// the sides, where the rounded corners cut), and boxes whose own content doesn't fit.
// Returns "tab: problem, problem" lines; nothing listed means nothing is cut.
(async () => {
  const out = [];
  for (const tab of ['media', 'radio', 'prayer', 'timer', 'sound', 'system', 'notes', 'clip']) {
    if (!document.querySelector(`#v-${tab}`)) continue;
    selectTab(tab);
    render();
    await new Promise((r) => setTimeout(r, 1200)); // the island grows for some tabs
    const isl = island.getBoundingClientRect();
    const view = document.querySelector(`#v-${tab}`);
    const bad = [];
    for (const el of view.querySelectorAll('*')) {
      const r = el.getBoundingClientRect();
      if (!r.width || !r.height || getComputedStyle(el).visibility === 'hidden') continue;
      // inside a list that scrolls, being past the edge is fine: it scrolls into view
      let p = el.parentElement;
      let scrolls = false;
      while (p && p !== view) {
        const o = getComputedStyle(p);
        if (/(auto|scroll)/.test(o.overflowY + o.overflowX)) { scrolls = true; break; }
        p = p.parentElement;
      }
      if (scrolls) continue;
      const name = el.id ? `#${el.id}` : `${el.tagName.toLowerCase()}.${[...el.classList].join('.')}`;
      // (the content ends 16 px in; 2 px of rounding allowed)
      if (r.bottom > isl.bottom - 14 || r.right > isl.right - 14 || r.left < isl.left + 14) bad.push(`${name} edge`);
      const cs = getComputedStyle(el);
      if ((cs.overflowY === 'hidden' || cs.overflow === 'hidden') && el.scrollHeight > el.clientHeight + 2 && el.children.length) bad.push(`${name} inner`);
    }
    out.push(`${tab}: ${[...new Set(bad)].slice(0, 8).join(', ')}`);
  }
  return out;
})()
