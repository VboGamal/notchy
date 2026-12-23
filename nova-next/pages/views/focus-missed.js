// my version: focus sessions (Timer tab) hold other apps' notifications: none shows while you
// focus; when the session ends, one toast says how many came, and the Clipboard tab lists them.
(() => {
  const missed = [];
  const focusing = () => island.classList.contains('focus-on');
  window.focusHold = (n) => {
    if (!focusing()) return false;
    missed.push({ app: n.app || '', text: n.body ? `${n.title || n.app}: ${n.body}` : (n.title || n.app || ''), id: n.id, at: Date.now() });
    render();
    return true;
  };

  // the list, at the top of the Clipboard tab while there is something in it
  const card = document.createElement('div');
  card.className = 'nt-card nt-missed';
  card.hidden = true;
  card.innerHTML = '<div class="nt-missed-head"><small>While you focused</small><button class="mini-btn" aria-label="Clear">' + ICON_X + '</button></div><div class="nt-missed-list"></div>';
  $('#v-clip').prepend(card);
  card.querySelector('button').addEventListener('click', (e) => { e.stopPropagation(); missed.length = 0; render(); });
  // (1.1) one line, the newest and how many came; a click shows them all
  card.addEventListener('click', () => card.classList.toggle('open'));
  window.addEventListener('island:mode', (e) => { if (e.detail.mode !== 'expanded') card.classList.remove('open'); });
  function render() {
    card.hidden = !missed.length;
    if (!missed.length) card.classList.remove('open');
    island.classList.toggle('has-missed', missed.length > 0);
    const n = missed.length > 1 ? `<span class="n">${missed.length}</span>` : '';
    card.querySelector('.nt-missed-list').innerHTML = missed.slice(-20).reverse().map((m, i) => `<div class="nt-missed-row" dir="auto">${i ? '' : n}<b>${esc(m.app)}</b><span>${esc(m.text)}</span></div>`).join('');
  }

  // the session ends: what came during it
  let was = focusing();
  new MutationObserver(() => {
    const now = focusing();
    if (was && !now && missed.length) {
      const n = missed.length;
      showToast('appnote', `${n} notification${n > 1 ? 's' : ''} while you focused`, 'Show', 0, 8000);
      document.querySelector('.l-toast').classList.add('noicon');
      state.toastAction = () => {
        state.pinned = true;
        bridge.setPinned(true);
        selectTab('clip');
        window.render();
      };
    }
    was = now;
  }).observe(island, { attributes: true, attributeFilter: ['class'] });
})();
