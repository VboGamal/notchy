// my version: the Notes tab. A quick note (Ctrl+Alt+N from anywhere opens the island here, Enter
// saves and closes), the notes kept on this PC (the page's local storage), and the clipboard
// history moved in from the System tab.
(() => {
  const KEY = 'my-notes';
  const load = () => { try { return JSON.parse(localStorage.getItem(KEY)) || []; } catch { return []; } };
  const save = (list) => { try { localStorage.setItem(KEY, JSON.stringify(list)); } catch { /* not kept: still shown */ } };
  let notes = load();

  // the tab, after System
  const tab = document.createElement('button');
  tab.setAttribute('role', 'tab');
  tab.className = 'tab';
  tab.dataset.tab = 'notes';
  tab.setAttribute('aria-label', 'Notes');
  tab.innerHTML = '<svg class="s" viewBox="0 0 24 24"><path d="M15.5 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V8.5z"/><path d="M15 3v6h6"/><path d="M8 13h8M8 17h5"/></svg><span>Notes</span>';
  $('.tab[data-tab="system"]').after(tab);
  tab.addEventListener('click', () => selectTab('notes'));

  const view = document.createElement('section');
  view.id = 'v-notes';
  view.className = 'view';
  view.setAttribute('role', 'tabpanel');
  view.innerHTML = `
    <label class="nt-write"><input id="nt-text" type="text" maxlength="500" placeholder="Write a note" autocomplete="off"><kbd>Ctrl + Alt + N</kbd></label>
    <div class="nt-cols">
      <div class="nt-card"><small>Notes</small><div id="nt-list"></div></div>
    </div>`;
  $('#v-system').after(view);
  view.querySelector('.nt-cols').append($('#v-system .clips'));

  const input = $('#nt-text');
  const list = $('#nt-list');
  function render() {
    list.innerHTML = '';
    if (!notes.length) {
      list.innerHTML = '<div class="nt-empty">Your notes show up here</div>';
      return;
    }
    notes.forEach((n, i) => {
      const row = document.createElement('div');
      row.className = 'nt-row';
      const text = document.createElement('button');
      text.className = 'nt-item';
      text.dir = 'auto';
      text.title = 'Click to copy';
      text.textContent = n.text;
      text.addEventListener('click', () => { bridge.copyText?.(n.text); text.classList.add('copied'); });
      const del = document.createElement('button');
      del.className = 'mini-btn';
      del.setAttribute('aria-label', 'Delete note');
      del.innerHTML = ICON_X;
      del.addEventListener('click', () => { notes.splice(i, 1); save(notes); render(); });
      row.append(text, del);
      list.append(row);
    });
  }
  render();

  // typing needs keyboard focus, which the island's window only takes while asked
  const done = () => {
    bridge.focusInput(false);
    input.blur();
  };
  input.addEventListener('pointerdown', () => { bridge.focusInput(true); setTimeout(() => input.focus(), 60); });
  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && input.value.trim()) {
      notes.unshift({ text: input.value.trim(), at: Date.now() });
      notes = notes.slice(0, 50);
      save(notes);
      input.value = '';
      render();
      if (opened) close();
    } else if (e.key === 'Escape') {
      close();
    }
  });

  // Ctrl+Alt+N: open on Notes, ready to type; Enter or Escape closes it again
  let opened = false;
  function close() {
    done();
    if (!opened) return;
    opened = false;
    state.pinned = false;
    state.hover = false;
    bridge.setPinned(false);
    window.render();
  }
  bridge.onNoteNow?.(() => {
    opened = true;
    state.pinned = true;
    bridge.setPinned(true);
    selectTab('notes');
    window.render();
    bridge.focusInput(true);
    setTimeout(() => input.focus(), 120);
  });

  setInterval(() => island.classList.toggle('tab-notes', state.tab === 'notes'), 300);
})();
