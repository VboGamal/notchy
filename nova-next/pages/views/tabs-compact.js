// my version (1.1): the smaller open island (Liquid, 500 x 260). The tabs are icons, the open one
// with its name, so each icon tells its name under the mouse. Quran Radio, when it is on, sits
// inside Media: "Playing" and "Radio" at the top of both, and the Media tab stays lit for it.
(() => {
  for (const t of $$('.tab')) t.title = t.querySelector('span')?.textContent || t.getAttribute('aria-label') || '';

  const liquid = () => document.body.dataset.theme === 'liquid';
  const pick = (on) => {
    const seg = document.createElement('div');
    seg.className = 'src-seg';
    seg.innerHTML = `<button data-to="media" class="${on === 'media' ? 'on' : ''}">Playing</button><button data-to="radio" class="${on === 'radio' ? 'on' : ''}">Radio</button>`;
    seg.addEventListener('click', (e) => { const b = e.target.closest('[data-to]'); if (b) selectTab(b.dataset.to); });
    return seg;
  };
  $('#v-media .m-head').append(pick('media'));
  $('#v-radio .m-head')?.append(pick('radio'));

  const select = window.selectTab;
  window.selectTab = (tab) => {
    select(tab);
    if (tab === 'radio' && liquid()) $('.tab[data-tab="media"]').classList.add('active');
  };
  setInterval(() => island.classList.toggle('has-radio', !!state.radioTab), 1000);
})();
