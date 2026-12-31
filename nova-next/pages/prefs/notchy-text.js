// my version (Notchy): the Settings window without Nova's name, pages or links. Text is rewritten
// as it appears (also what the scripts and the Arabic translation put in later); the Support,
// More by Nova and Plugins pages, the socials, the news and the update rows are hidden.
(() => {
  const SWAP = [
    [/Nova Island/g, 'Notchy'],
    [/Original Nova/g, 'Original'],
    [/Nova's Fajr adhan/g, 'Built-in Fajr adhan'],
    [/Nova's adhan/g, 'Built-in adhan'],
    [/\bNova\b/g, 'Notchy'],
  ];
  const swap = (s) => SWAP.reduce((t, [re, to]) => t.replace(re, to), s);
  console.assert(swap('none of them makes Nova heavier') === 'none of them makes Notchy heavier' && swap("Nova's adhan") === 'Built-in adhan' && swap('Original Nova') === 'Original', 'notchy-text: swap');

  function fix(root) {
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      // Nova Island's own copyright keeps its name
      if (n.nodeValue.includes('Nova') && !n.parentElement?.closest('#credit-row')) n.nodeValue = swap(n.nodeValue);
    }
    for (const el of (root.querySelectorAll ? root.querySelectorAll('[title], [aria-label], [placeholder]') : [])) {
      for (const a of ['title', 'aria-label', 'placeholder']) {
        const v = el.getAttribute(a);
        if (v && v.includes('Nova')) el.setAttribute(a, swap(v));
      }
    }
  }

  fix(document.body);
  document.title = swap(document.title);
  new MutationObserver((list) => {
    for (const m of list) {
      if (m.type === 'characterData') {
        if (m.target.nodeValue.includes('Nova')) m.target.nodeValue = swap(m.target.nodeValue);
      } else {
        for (const n of m.addedNodes) {
          if (n.nodeType === 3) { if (n.nodeValue.includes('Nova')) n.nodeValue = swap(n.nodeValue); } else if (n.nodeType === 1) fix(n);
        }
      }
    }
  }).observe(document.body, { childList: true, subtree: true, characterData: true });
})();
