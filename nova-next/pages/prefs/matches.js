// My version: Settings › Matches. The teams and the leagues the island follows. Pictures come from the
// app, asked for the first time this page is on screen.
(() => {
  const api = window.prefs;
  const $ = (s) => document.querySelector(s);
  const [page, box, find, q] = ['#matches', '#mt-results', '#mt-find', '#mt-q'].map($);
  let now = null;

  function show(v) {
    now = v;
    $('#mt-on').checked = v.on;
    document.querySelectorAll('.mt-more').forEach((e) => { e.hidden = !v.on; });
    if (!v.on) find.hidden = box.hidden = true;
    $('#mt-sound').checked = v.sound;
    document.querySelectorAll('#mt-before button').forEach((b) => b.setAttribute('aria-checked', String(+b.value === v.before)));
    $('#mt-add').disabled = v.teams.length >= v.most;
    teams();
    const chips = $('#mt-leagues');
    if (!chips.children.length) {
      chips.append(...v.all.map(([slug, name, id]) => {
        const c = document.createElement('label');
        c.className = 'chip';
        c.innerHTML = '<input type="checkbox"><img width="20" height="20" alt=""><b></b>';
        c.querySelector('input').value = slug;
        c.querySelector('img').dataset.id = id;
        c.querySelector('b').textContent = name;
        return c;
      }));
      chips.addEventListener('change', () => set({ leagues: [...chips.querySelectorAll('input:checked')].map((i) => i.value) }));
    }
    chips.querySelectorAll('input').forEach((i) => { i.checked = v.leagues.includes(i.value); });
  }
  async function set(v) {
    show(await api.setMatches(v));
    saved();
  }
  async function pictures(leagues, imgs) {
    const got = await api.matchPictures(leagues, imgs.map((i) => i.dataset.id));
    // a team changed meanwhile has another number by now
    imgs.forEach((i) => { if (got[i.dataset.id]) i.src = got[i.dataset.id]; });
  }
  // a row for each team: what is told of its matches, and its cross. The rows that stay keep their picture
  const SAYS = [['start', 'Before'], ['lineup', 'Line-up'], ['goals', 'Goals']];
  let seen = false;
  function teams() {
    const list = $('#mt-teams');
    const had = new Map([...list.children].map((r) => [r.dataset.id, r]));
    list.replaceChildren(...now.teams.map((t) => {
      const r = had.get(t.id) || row(t);
      r.querySelectorAll('.mt-say').forEach((b) => b.setAttribute('aria-pressed', String(t[b.value])));
      return r;
    }));
    if (seen) crests();
  }
  function crests() {
    const l = [...document.querySelectorAll('#mt-teams img:not([src])')];
    if (l.length) pictures(false, l);
  }
  function row(t) {
    const r = document.createElement('div');
    r.className = 'row';
    r.dataset.id = t.id;
    r.innerHTML = `<img width="28" height="28" alt=""><b data-no-i18n></b><div class="mt-says">${SAYS.map(([k, said]) => `<button class="mt-say" value="${k}">${said}</button>`).join('')}</div><button class="mt-drop" data-no-i18n>✕</button>`;
    r.querySelector('img').dataset.id = t.id;
    r.querySelector('b').textContent = t.name;
    r.querySelector('.mt-drop').setAttribute('aria-label', `Remove ${t.name}`);
    r.querySelector('.mt-drop').addEventListener('click', () => set({ teams: now.teams.filter((x) => x.id !== t.id) }));
    r.querySelectorAll('.mt-say').forEach((b) => b.addEventListener('click', () => set({ teams: now.teams.map((x) => (x.id === t.id ? { ...x, [b.value]: !x[b.value] } : x)) })));
    return r;
  }

  async function search() {
    const text = q.value.trim();
    if (text.length < 2) return;
    const say = (t) => { box.innerHTML = '<div class="none"></div>'; box.firstChild.textContent = t; };
    box.hidden = false;
    say('Searching…');
    const found = await api.searchTeam(text);
    if (!found) return say('Search failed. Check your connection.');
    if (!found.length) return say('No results');
    box.replaceChildren(...found.map((t) => {
      const b = document.createElement('button');
      b.dir = 'ltr';
      b.innerHTML = '<img width="20" height="20" alt=""><b data-no-i18n></b><span data-no-i18n></span>';
      b.querySelector('img').dataset.id = t[0];
      b.querySelector('b').textContent = t[1];
      b.querySelector('span').textContent = t[2];
      b.addEventListener('click', async () => {
        find.hidden = box.hidden = true;
        q.value = '';
        await set({ teams: [...now.teams, { id: t[0], name: t[1] }] });
      });
      return b;
    }));
    pictures(false, [...box.querySelectorAll('img')]);
  }

  // the Store's package shows short names where the others show crests: the looks to choose from,
  // each as the app draws it
  async function names() {
    const looks = await api.teamNames();
    if (!looks) return;
    const group = document.createElement('div');
    group.className = 'group mt-more';
    group.hidden = !now.on;
    group.innerHTML = '<h2>Team name design</h2><div class="card"><div class="row looks-row"><div class="looks" id="mt-names" role="radiogroup" aria-label="Team name design"></div></div></div>';
    // the names stay English in Arabic too
    const NAMES = { slash: 'Broadcast', neon: 'Neon', block: '3D letters', liquid: 'Liquid glass', coin: 'Medal', scarf: 'Scarf' };
    const cards = looks.map(([key, teams]) => {
      const card = document.createElement('button');
      card.type = 'button';
      card.className = 'look names';
      card.setAttribute('role', 'radio');
      const stage = document.createElement('div');
      stage.append(...teams.map(({ side, px }) => {
        const c = document.createElement('canvas');
        c.width = c.height = side;
        c.getContext('2d').putImageData(new ImageData(Uint8ClampedArray.from(atob(px), (b) => b.charCodeAt(0)), side, side), 0, 0);
        return c;
      }));
      const said = document.createElement('span');
      said.dataset.noI18n = '';
      said.textContent = NAMES[key];
      card.append(stage, said);
      card.addEventListener('click', () => {
        api.setFeatures({ teamName: key });
        mark({ teamName: key });
      });
      return [key, card];
    });
    const mark = (f) => cards.forEach(([key, card]) => card.setAttribute('aria-checked', String(key === (f.teamName || 'slash'))));
    group.querySelector('.looks').append(...cards.map((c) => c[1]));
    $('#mt-leagues').closest('.group').before(group);
    mark(await api.features());
    api.onFeatures(mark);
  }

  $('#mt-on').addEventListener('change', (e) => set({ on: e.target.checked }));
  $('#mt-sound').addEventListener('change', (e) => set({ sound: e.target.checked }));
  $('#mt-before').addEventListener('click', (e) => { if (e.target.value) set({ before: +e.target.value }); });
  $('#mt-add').addEventListener('click', () => {
    find.hidden = !find.hidden;
    box.hidden = true;
    if (!find.hidden) q.focus();
  });
  $('#mt-go').addEventListener('click', search);
  q.addEventListener('keydown', (e) => { if (e.key === 'Enter') search(); });

  api.matches().then((v) => {
    show(v);
    new IntersectionObserver((l, o) => {
      if (!l.some((e) => e.isIntersecting)) return;
      o.disconnect();
      seen = true;
      crests();
      names();
      pictures(true, [...document.querySelectorAll('#mt-leagues img')]);
    }).observe(page);
  });
})();
