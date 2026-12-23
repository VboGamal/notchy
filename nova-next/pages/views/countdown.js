// my version: countdowns, (1.1) in the Timer tab under the presets. Ramadan is there by itself; any other day can be
// added with a name and a date (kept on this PC, in the page's local storage).
(() => {
  const KEY = 'my-countdowns';
  // the first day of Ramadan, by the astronomical calendar (a local moon sighting can move it a day)
  // shortcut: dates written out until 1452 AH (2030), add more then
  const RAMADAN = ['2027-02-08', '2028-01-28', '2029-01-16', '2030-01-05', '2030-12-26'];
  const load = () => { try { return JSON.parse(localStorage.getItem(KEY)) || []; } catch { return []; } };
  const save = (l) => { try { localStorage.setItem(KEY, JSON.stringify(l)); } catch { /* shown, not kept */ } };
  let mine = load();

  const DAY = 864e5;
  const midnight = (d) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  // whole days from today to "YYYY-MM-DD" (0 on the day itself)
  const daysTo = (ymd, now = new Date()) => {
    const [y, m, d] = ymd.split('-').map(Number);
    return Math.round((new Date(y, m - 1, d).getTime() - midnight(now)) / DAY);
  };
  console.assert(daysTo('2027-01-02', new Date(2027, 0, 1, 23, 59)) === 1 && daysTo('2027-01-01', new Date(2027, 0, 1, 8)) === 0, 'countdown: days');
  const nextRamadan = () => RAMADAN.find((d) => daysTo(d) >= -29); // during Ramadan it stays, as "day n"

  const row = document.createElement('div');
  row.className = 'cd';
  row.dir = 'ltr';
  row.lang = 'en';
  const box = document.createElement('div');
  box.className = 'cd-box';
  box.innerHTML = '<small class="cd-label">Countdowns</small>';
  box.append(row);
  $('#v-timer .tm-side').append(box);
  // more countdowns than fit: the mouse wheel moves them sideways
  row.addEventListener('wheel', (e) => { if (row.scrollWidth > row.clientWidth) { row.scrollLeft += e.deltaY; e.preventDefault(); e.stopPropagation(); } }, { passive: false });

  let adding = false;
  // what was typed stays if the island closes before Add (the form comes back filled in)
  const draft = { name: '', date: '' };
  function render() {
    const items = [];
    const r = nextRamadan();
    if (r) items.push({ name: 'Ramadan', date: r, fixed: true });
    mine.forEach((c, i) => items.push({ ...c, i }));
    row.innerHTML = '';
    for (const c of items) {
      const n = daysTo(c.date);
      const chip = document.createElement('div');
      chip.className = 'cd-chip';
      const when = n > 1 ? `<b>${n}</b> days` : n === 1 ? '<b>Tomorrow</b>' : n === 0 ? '<b>Today</b>' : c.fixed ? `Day <b>${1 - n}</b>` : `<b>${-n}</b> days ago`;
      chip.innerHTML = `<small>${esc(c.name)}</small><span>${when}</span>`;
      if (!c.fixed) {
        const x = document.createElement('button');
        x.className = 'mini-btn cd-x';
        x.setAttribute('aria-label', `Remove ${c.name}`);
        x.innerHTML = ICON_X;
        x.addEventListener('click', () => { mine.splice(c.i, 1); save(mine); render(); });
        chip.append(x);
      }
      row.append(chip);
    }
    if (adding) {
      const form = document.createElement('form');
      form.className = 'cd-chip cd-form';
      form.innerHTML = '<input name="name" maxlength="30" placeholder="Name, like Exam" required><input name="date" type="date" required><button class="cd-save">Add</button>';
      form.name.value = draft.name;
      form.date.value = draft.date;
      form.addEventListener('input', () => { draft.name = form.name.value; draft.date = form.date.value; });
      const typing = () => bridge.focusInput(true);
      form.addEventListener('pointerdown', typing);
      form.addEventListener('submit', (e) => {
        e.preventDefault();
        const name = form.name.value.trim();
        const date = form.date.value;
        if (!name || !/^\d{4}-\d{2}-\d{2}$/.test(date)) return;
        mine.push({ name, date });
        mine.sort((a, b) => a.date.localeCompare(b.date));
        save(mine);
        draft.name = draft.date = '';
        adding = false;
        bridge.focusInput(false);
        render();
      });
      form.addEventListener('keydown', (e) => { if (e.key === 'Escape') { draft.name = draft.date = ''; adding = false; bridge.focusInput(false); render(); } });
      row.append(form);
      bridge.focusInput(true);
      setTimeout(() => form.name.focus({ preventScroll: true }), 60);
    } else {
      const add = document.createElement('button');
      add.className = 'cd-chip cd-add';
      add.innerHTML = `${ICON_PLUS}<span>Add a countdown</span>`;
      add.title = 'Add a countdown';
      add.addEventListener('click', () => { adding = true; render(); });
      row.append(add);
    }
  }
  render();
  // the days change at midnight; the form goes when the island closes
  let day = new Date().getDate();
  setInterval(() => {
    if (new Date().getDate() !== day) { day = new Date().getDate(); render(); }
  }, 1000);
  window.addEventListener('island:mode', (e) => {
    if (e.detail.mode !== 'expanded' && adding) { adding = false; bridge.focusInput(false); render(); }
  });
})();
