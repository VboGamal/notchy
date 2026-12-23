// my version: focus sessions (Timer tab) hold other apps' notifications: none shows while you
// focus; when the session ends, one toast says how many came, and the Notes tab lists them.
(() => {
  const missed = [];
  const focusing = () => island.classList.contains('focus-on');
  window.focusHold = (n) => {
    if (!focusing()) return false;
    missed.push({ app: n.app || '', text: n.body ? `${n.title || n.app}: ${n.body}` : (n.title || n.app || ''), id: n.id, at: Date.now() });
    render();
    return true;
  };

  // the list, at the top of the Notes tab while there is something in it
  const card = document.createElement('div');
  card.className = 'nt-card nt-missed';
  card.hidden = true;
  card.innerHTML = '<div class="nt-missed-head"><small>While you focused</small><button class="mini-btn" aria-label="Clear">' + ICON_X + '</button></div><div class="nt-missed-list"></div>';
  $('#v-notes').prepend(card);
  card.querySelector('button').addEventListener('click', () => { missed.length = 0; render(); });
  function render() {
    card.hidden = !missed.length;
    island.classList.toggle('has-missed', missed.length > 0);
    card.querySelector('.nt-missed-list').innerHTML = missed.slice(-20).reverse().map((m) => `<div class="nt-missed-row" dir="auto"><b>${esc(m.app)}</b><span>${esc(m.text)}</span></div>`).join('');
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
        selectTab('notes');
        window.render();
      };
    }
    was = now;
  }).observe(island, { attributes: true, attributeFilter: ['class'] });
})();
