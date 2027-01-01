// The notch itself, rebuilt in HTML so it can be pressed: the same pieces,
// words and sample content as the app's own pictures. Nothing here is real data.
import { ICONS, QR } from './icons.js';

const $ = (q, el = document) => el.querySelector(q);
const icon = (n, c = '') => `<svg class="i ${c}" viewBox="0 0 24 24" aria-hidden="true">${ICONS[n]}</svg>`;
const bar = v => `<i class="bar"><b style="width:${v}%"></b></i>`;
const slide = (id, v, label) => `<input class="slide" type="range" aria-label="${label}" min="0" max="100" value="${v}" style="--v:${v}%">`;
// the clubs' own crests, as the GitHub version shows them (the Store version has none)
export const TEAM = { BAR: 'Barcelona', RMA: 'Real Madrid', AHL: 'Al Ahly', ZAM: 'Zamalek', SEV: 'Sevilla', BET: 'Real Betis', ATM: 'Atlético', GET: 'Getafe' };
export const crest = t => `<img class="shield" src="img/club-${t}.webp" width="192" height="192" alt="" draggable="false">`;
const BAR = crest('BAR'), RMA = crest('RMA');
const MATCHES = [{ a: 'BAR', b: 'RMA', league: 'LALIGA', live: true }, { a: 'SEV', b: 'BAR', league: 'LALIGA', day: 'Tomorrow', at: '10:00', left: 'in 28 h' }, { a: 'BAR', b: 'BET', league: 'LALIGA', day: 'Tuesday', at: '10:00', left: 'in 4 days' },
  { a: 'ATM', b: 'BAR', league: 'LALIGA', day: '24 Jan', at: '5:15', left: 'in 9 days' }, { a: 'AHL', b: 'ZAM', league: 'Egyptian League', day: 'Sunday', at: '5:00', left: 'in 2 days' }, { a: 'GET', b: 'RMA', league: 'LALIGA', day: 'Monday', at: '8:30', left: 'in 3 days' }];
const PITCH = [[1, 'Lopez', 5, 50], [3, 'Diaz', 18, 14], [4, 'Marin', 18, 38], [5, 'Silva', 18, 62], [2, 'Costa', 18, 86], [10, 'Vega', 31, 18], [6, 'Torres', 31, 50, 'y'], [8, 'Reyes', 31, 82], [11, 'Cruz', 44, 18], [9, 'Leon', 44, 50], [7, 'Ramos', 44, 82],
  [1, 'Soto', 95, 50], [2, 'Rubio', 85, 14], [5, 'Prieto', 85, 38], [4, 'Navas', 85, 62, 'r'], [3, 'Lara', 85, 86], [8, 'Mora', 75, 27], [6, 'Blanco', 75, 73], [10, 'Moreno', 65, 18], [7, 'Vidal', 65, 50], [9, 'Campos', 65, 82], [11, 'Ortiz', 55.5, 50]];
const STANDINGS = [['BAR', 18, 43], ['RMA', 18, 41], ['ATM', 18, 38], ['BET', 18, 30], ['SEV', 18, 27]];
const COVER = `<svg class="cover" viewBox="0 0 100 100" aria-hidden="true"><path fill="url(#cv)" d="M0 0h100v100H0z"/><circle cx="50" cy="50" r="20" fill="#ffd495"/><path fill="#1d1038" d="M0 70 30 48l17 17 22-20 31 24v31H0z"/><path fill="#ffd495" d="M48 72h5l5 28H43z"/></svg>`;

const WAVE = `<span class="wave" aria-hidden="true">${'<b></b>'.repeat(5)}</span>`;
const SONGS = [['Night Drive', 'The Lanterns', 200, ['City lights are calling me home', 'Every window hums along', 'Turn the radio up again']],
  ['Paper Boats', 'Blue Courtyard', 174, ['Fold the map and let it float', 'Down the street when it rains', 'We were captains after school']],
  ['Ninth Floor', 'The Lanterns', 226, ['The lift is slow, the moon is not', 'Somebody is cooking rice', 'Leave the balcony door open']]];

const st = { view: 'list', team: 'all', mute: new Set([3]), mem: 61, song: 0, at: 83, playing: true, goal: 0, left: 1031, running: true, came: false,
  notes: ['Buy a cable for the monitor', 'Water the plants'],
  alerts: [['Mona', 'Call me when you can', 'now', '#2bd66e'], ['Sara', 'See you at seven', '10 min', '#2bd66e'], ['Omar', 'الماتش الساعة كام؟', '20 min', '#6d7cff']],
  clips: [['Image', 'IMG_2041.jpg', 'Phone'], ['AlignLeft', 'See you at the station at six', 'Phone'], ['Link', 'https://example.com/recipe', '']] };
const mmss = t => `${Math.floor(t/60)}:${String(Math.floor(t%60)).padStart(2, '0')}`;

const score = () => st.goal ? '2 - 1' : '1 - 1', minute = () => st.goal ? "67'" : "66'";
const bell = i => `<button class="bell ${st.mute.has(i) ? 'off' : ''}" data-bell="${i}" aria-pressed="${!st.mute.has(i)}" aria-label="Alerts for this match">${icon(st.mute.has(i) ? 'BellOff' : 'Bell')}</button>`;
const GOAL = '<div class="goal" aria-hidden="true">GOOOAL!</div>';
const facts = () => `<li><em>12'</em>${icon('Ball')}<span>A. Leon</span></li><li><em>45'</em>${icon('Ball')}<span>J. Moreno (P)</span></li><li class="third" ${st.goal ? '' : 'hidden'}><em>67'</em>${icon('Ball')}<span>P. Ramos</span></li>`;
function matchList() {
  const mine = MATCHES.map((m, i) => ({ ...m, i })).filter(m => st.team === 'all' || m.a === st.team || m.b === st.team), [m, ...rest] = mine;
  const side = t => `<div>${crest(t)}<span>${TEAM[t]}</span></div>`;
  return `<div class="bigmatch match glass"><small>${m.league}</small>${bell(m.i)}${side(m.a)}<div class="score">${m.live ? `<em>Now</em><strong class="sc">${score()}</strong><em class="pill minute">${minute()}</em>` : `<small>${m.day}</small><strong>${m.at}<i>PM</i></strong><em class="pill">${m.left}</em>`}</div>${side(m.b)}${m.live ? `<button class="whole" data-view="pitch" aria-label="Show the line-ups"></button>${GOAL}` : ''}</div>
    ${rest.length ? `<div class="nexts">${rest.slice(0, 3).map(n => `<div class="glass"><small>${n.day}</small>${bell(n.i)}<p>${crest(n.a)}${crest(n.b)}</p><b>${n.at}<i>PM</i></b></div>`).join('')}</div>` : ''}`;
}
const pitchHead = (to, name) => `<div class="phead"><button data-view="list">Matches</button><span>${BAR}<strong class="sc">${score()}</strong>${RMA}<em class="minute">${minute()}</em></span><button data-view="${to}">${name}</button></div>`;
const matchPitch = () => `<div class="lineup match glass">${pitchHead('events', 'Events')}<div class="pitch"><i class="box"></i><i class="box b"></i><small>4-3-3</small><small class="b">4-2-3-1</small>${PITCH.map((p, i) => `<span style="left:${p[2]}%;top:${p[3]}%" class="${i > 10 ? 'b' : ''} ${p[4] || ''}"><b>${p[0]}</b>${p[1]}</span>`).join('')}</div>${GOAL}</div>`;
const matchEvents = () => `<div class="lineup match glass">${pitchHead('pitch', 'Line-ups')}<ul class="facts">${facts()}</ul>${GOAL}</div>`;
const matchTable = () => `<div class="lineup glass"><div class="phead"><button data-view="list">Matches</button><span>LALIGA</span><i></i></div><table class="table"><tr><th></th><th>Team</th><th>Played</th><th>Points</th></tr>${STANDINGS.map((r, i) => `<tr class="${i ? '' : 'me'}"><td>${i + 1}</td><td>${crest(r[0])} ${TEAM[r[0]]}</td><td>${r[1]}</td><td>${r[2]}</td></tr>`).join('')}</table></div>`;
// the tall panel keeps its own, older list
const sideMatches = () => `<div class="match glass"><small>LALIGA</small><div>${BAR}<span>Barcelona</span></div><div class="score"><strong class="sc">${score()}</strong></div><div>${RMA}<span>Real Madrid</span></div><em class="minute">${minute()}</em>${GOAL}</div><div class="rows">${MATCHES.slice(1, 5).map(m => `<p class="glass"><span>${crest(m.a)}${TEAM[m.a]}<br>${crest(m.b)}${TEAM[m.b]}</span><small>${m.day}<br>${m.at} PM</small></p>`).join('')}</div>`;
const filters = () => `<div class="filters"><button data-team="all" class="${st.team === 'all' ? 'sel' : ''}">All</button>${['BAR', 'RMA', 'AHL'].map(t => `<button data-team="${t}" class="${st.team === t ? 'sel' : ''}" aria-label="${TEAM[t]}">${crest(t)}</button>`).join('')}<button data-view="table" class="${st.view === 'table' ? 'sel' : ''}" aria-label="Standings">${icon('Menu')}</button></div>`;

const TABS = {
  media: ['Media', 'Music', () => { const g = SONGS[st.song]; return `<div class="media ${st.playing ? 'on' : ''}">${COVER}<div class="song"><div class="row"><div><h4>${g[0]}</h4><p>${g[1]}</p></div>${WAVE}</div>
    <p class="lyric">${g[3][0]}</p><div class="time"><span class="at">${mmss(st.at)}</span><i class="bar"><b class="fill"></b></i><span class="rest"></span></div>
    <div class="keys"><button data-do="prev" aria-label="Previous song">${icon('SkipBack', 'full')}</button><button class="big" data-do="play" aria-label="Play or pause">${icon(st.playing ? 'Pause' : 'Play', 'full')}</button><button data-do="next" aria-label="Next song">${icon('SkipForward', 'full')}</button></div></div></div>`; }],
  matches: ['Matches', 'Ball', (u) => u.slim ? sideMatches() : ({ list: matchList, pitch: matchPitch, events: matchEvents, table: matchTable })[st.view]()],
  prayer: ['Prayer', 'Moon', () => `<div class="prayer" dir="rtl"><div class="next"><small>الصلاة القادمة</small><h4>العصر</h4><strong dir="ltr" class="until">2:13:00</strong><p>اليوم <bdi>2:43 PM</bdi></p><p class="hijri">14 رجب 1448</p></div>
    <ul>${[['الفجر', '5:16 AM', 'past'], ['الشروق', '6:48 AM', 'past'], ['الظهر', '11:54 AM', 'past'], ['العصر', '2:43 PM', 'now'], ['المغرب', '5:01 PM', ''], ['العشاء', '6:24 PM', '']].map(p => `<li class="${p[2]}"><span>${p[0]}</span><bdi>${p[1]}</bdi></li>`).join('')}</ul></div>`],
  timer: ['Timer', 'Timer', () => `<div class="timer"><div class="ring"><strong class="left-t">${mmss(st.left)}</strong><small>Focus 1</small></div><div class="set"><div class="chips">${[5, 10, 25, 50].map(n => `<button data-min="${n}" class="${n === 25 ? 'sel' : ''}">${n}<small>m</small></button>`).join('')}</div>
    <div class="chips"><button data-do="less" aria-label="One minute less">${icon('Minus')}</button><button data-do="more" aria-label="One minute more">${icon('Plus')}</button><button class="wide" data-do="pause">${st.running ? 'Pause' : 'Start'}</button></div><div class="count">${[['Ramadan', 47], ['Holiday', 23], ['Exam', 68]].map(c => `<p class="glass">${c[0]}<br><em>${c[1]}</em> days</p>`).join('')}</div></div></div>`],
  sound: ['Sound', 'Volume2', () => `<div class="two"><div class="glass"><p class="row">Speaker <output>60%</output></p>${slide('v-main', 60, 'Speaker volume')}<p class="row dim">${icon('Mic')} Mic on <kbd>Ctrl + Alt + K</kbd></p></div><div class="glass"><p>Apps</p>${[['Browser', 80], ['Music', 35], ['Game', 60]].map(a => `<p class="row app">${a[0]}${slide('v-' + a[0], a[1], a[0] + ' volume')}<output>${a[1]}%</output></p>`).join('')}</div></div>`],
  system: ['System', 'Activity', u => { const btn = `<button class="boost" data-do="boost"><span>Boost</span>${icon('Check')}</button>`;
    return `<div class="sys">${[['Internet', '2.5 MB/s', 0], ['Battery', '76%', 76], ['CPU', '23%', 23], ['GPU', '12%', 12]].map(a => `<div class="glass"><p class="row">${a[0]}<strong>${a[1]}</strong></p>${a[2] ? bar(a[2]) : '<small>42 ms</small>'}</div>`).join('')}<div class="glass mem"><p>Memory</p>${u.slim ? '' : btn}<p class="memv"><strong>${st.mem}%</strong><em>was 61%</em></p><i class="bar"><b class="membar" style="width:${st.mem}%"></b></i></div>${u.slim ? `<p class="row">${icon('Sun')}${slide('b', 60, 'Brightness')}<output>60%</output></p>${btn}` : ''}</div>`; }],
  notes: ['Notes', 'NotepadText', () => `<form class="list noteform"><div class="glass line"><input class="note-in" maxlength="60" placeholder="Write a note and press Enter" aria-label="Write a note"><kbd>Ctrl + Alt + N</kbd></div>${st.notes.slice(0, 3).map((n, i) => `<div class="glass line"><span class="t" dir="auto" data-note="${i}"></span><button type="button" data-rm="${i}" aria-label="Remove this note">${icon('X')}</button></div>`).join('')}</form>`],
  clipboard: ['Clipboard', 'Clipboard', () => `<div class="list">${st.clips.map((c, i) => `<button class="glass line" data-clip="${i}">${icon(c[0], 'mint')}<span class="t">${c[1]}</span><small>${c[2]}</small></button>`).join('')}<button class="chip" data-tab="phone">${icon('Smartphone')} Send and receive</button></div>`],
  alerts: ['Alerts', 'Bell', () => `<div class="list">${st.alerts.length ? st.alerts.map(a => `<div class="glass line"><svg class="i" viewBox="0 0 24 24" style="color:${a[3]}" aria-hidden="true">${ICONS.Bell}</svg><strong>${a[0]}</strong><span class="t" dir="auto">${a[1]}</span><small>${a[2]}</small></div>`).join('') + '<button class="chip" data-do="clear">Clear all</button>' : '<p class="none">No new notifications</p>'}</div>`],
  phone: ['Send and receive', null, () => `<div class="phone ${st.came ? 'came' : ''}"><svg class="qr" viewBox="-2 -2 ${QR.size + 4} ${QR.size + 4}" role="img" aria-label="A code that opens Notchy's page on GitHub"><path fill="#fff" d="M-2-2h${QR.size + 4}v${QR.size + 4}H-2z"/><path d="${QR.path}"/></svg>
    <div><h4>Send and receive</h4><p>Point the camera at the code. Same Wi-Fi as this PC.</p><div class="got">${COVER}<span><b>IMG_2041.jpg</b><br>From your phone</span>${icon('Check', 'mint')}</div><p class="wait"><i></i>Waiting</p></div></div>`],
};
const TOOLS = ['media', 'matches', 'prayer', 'timer', 'sound', 'system', 'notes', 'clipboard', 'alerts'];

const toolBtn = (tab, t, name = true) => { const on = tab === t || (t === 'clipboard' && tab === 'phone'); return `<button data-tab="${t}" class="${on ? 'sel' : ''}" aria-pressed="${on}" aria-label="${TABS[t][0]}">${icon(TABS[t][1])}${name ? `<span>${TABS[t][0]}</span>` : ''}</button>`; };
const grid = tab => `<div class="tools">${TOOLS.map(t => toolBtn(tab, t)).join('')}</div>`;
const calm = matchMedia('(prefers-reduced-motion: reduce)');
const all = [];

// One open notch. `root` hears the presses; `center` has the chosen tab; `left` and `right` are the
// pieces beside it; `slim` is the tall panel for the side of the screen, `tools` puts them under the tab.
export function mount(root, { center, left, right, bar: barEl, slim = false, tools = false, tab = 'media' }) {
  const u = { tab, slim, tools, center, view(v) { st.view = v; render(); }, st, hasBar: !!barEl, onTab() {}, render, renderSides, pick, goal, came, tick };
  function render() {
    const [name, , html] = TABS[u.tab], end = `${icon('Bell')}${icon('Pin')}${icon('Settings')}`;
    center.dataset.tab = u.tab;
    center.innerHTML = u.slim ? `<div class="rail">${TOOLS.map(t => toolBtn(u.tab, t, false)).join('')}</div><div class="body"><header><h3>${name}</h3><small>5:49 PM</small></header><div class="tab">${html(u)}</div><footer><small>17°</small><span>${end}</span></footer></div>`
      : `<header><h3>${name}</h3>${u.tab === 'matches' ? filters() : ''}<span class="ends">${end}</span></header><div class="tab">${html(u)}</div>${u.tools ? grid(u.tab) : ''}`;
    center.classList.toggle('demo', u.tools);
    center.querySelectorAll('[data-note]').forEach(e => { e.textContent = st.notes[+e.dataset.note]; });
    tick();
  }
  function renderSides() {
    if (left) left.innerHTML = `<header><strong class="clock">5:49 PM</strong><span class="day">${icon('Cloud', 'mint')} 17°<br><small>Thu 24</small></span></header><div class="glass pr"><div><strong>1:12:40</strong><small>7:02 PM</small></div><div dir="rtl"><small class="gold">الصلاة القادمة</small><strong>العشاء</strong></div></div><div class="glass ma">${BAR}<div><small>LALIGA</small><strong>2 - 1</strong><em>67'</em></div>${RMA}</div>`;
    if (right) right.innerHTML = grid(u.tab) + `<p class="row">${icon('Sun')}${slide('bright', 75, 'Brightness')}<output>75%</output></p><p class="row">${icon('Volume2')}${slide('volume', 62, 'Volume')}<output>62%</output></p>`;
    if (barEl) { const g = SONGS[st.song]; barEl.innerHTML = `${COVER}<p><b>${g[0]}</b><small>${g[1]}</small></p><button data-do="prev" aria-label="Previous song">${icon('SkipBack', 'full')}</button><button class="big" data-do="play" aria-label="Play or pause">${icon(st.playing ? 'Pause' : 'Play', 'full')}</button><button data-do="next" aria-label="Next song">${icon('SkipForward', 'full')}</button><span class="bartools">${['timer', 'sound', 'system', 'notes', 'clipboard', 'alerts'].map(t => toolBtn(u.tab, t, false)).join('')}</span>`; }
  }
  function goal() {
    const m = $('.match', center); if (!m || u.tab !== 'matches' || st.goal) return;
    st.goal = 1; m.classList.remove('scored'); void m.offsetWidth; m.classList.add('scored');
    setTimeout(() => center.querySelectorAll('.sc,.minute,.third').forEach(e => { if (e.matches('.sc')) e.textContent = score(); else if (e.matches('.third')) e.hidden = false; else e.textContent = minute(); }), 900);
  }
  function came() { st.came = true; $('.phone', center)?.classList.add('came'); }
  function pick(t) {
    u.tab = t; st.came = false; st.view = 'list'; if (t === 'matches') st.goal = 0;
    render();
    if (t === 'matches') setTimeout(goal, 900); if (t === 'phone') setTimeout(came, 1300);
    for (const el of [right, barEl]) el?.querySelectorAll('[data-tab]').forEach(b => { const on = b.dataset.tab === (t === 'phone' ? 'clipboard' : t); b.classList.toggle('sel', on); b.setAttribute('aria-pressed', on); });
    u.onTab(t);
  }
  function tick() {
    const q = c => $(c, center);
    if (u.tab === 'media' && q('.fill')) {
      const g = SONGS[st.song], line = g[3][Math.floor(st.at/5)%3], l = q('.lyric');
      q('.fill').style.width = st.at/g[2]*100 + '%'; q('.at').textContent = mmss(st.at); q('.rest').textContent = '-' + mmss(g[2] - st.at);
      if (l.textContent !== line) l.textContent = line;
    }
    if (u.tab === 'timer') { q('.left-t').textContent = mmss(st.left); q('.ring').style.setProperty('--p', Math.min(100, st.left/15) + '%'); }
    if (u.tab === 'prayer') { const t = 7980 - Math.floor(performance.now()/1000)%7980; q('.until').textContent = `${Math.floor(t/3600)}:${String(Math.floor(t/60)%60).padStart(2, '0')}:${String(t%60).padStart(2, '0')}`; }
  }

  // Boost: the button becomes a drop, memory is drawn into it from the bar, and the number goes down with it
  function boost(b) {
    if (b.dataset.on) return; b.dataset.on = 1;
    const mem = $('.mem', center), v = $('.memv strong', center), fill = $('.membar', center), from = st.mem, to = 48;
    mem.classList.remove('freed');
    b.classList.add('pull');
    const box = center.getBoundingClientRect(), k = box.width/center.offsetWidth || 1, at = (r, x, y) => [(r.left + r.width*x - box.left)/k, (r.top + r.height*y - box.top)/k];
    const steps = 18, take = calm.matches ? 1 : 1500, start = performance.now() + 260;
    for (let i = 0; i < steps && !calm.matches; i++) setTimeout(() => {
      if (!b.isConnected) return;
      const a = at(fill.getBoundingClientRect(), .55 + Math.random()*.45, .5), z = at(b.getBoundingClientRect(), .5, .5), d = document.createElement('i');
      d.className = 'mote'; center.append(d);
      const mx = a[0] + (z[0] - a[0])*.35 + (Math.random() - .5)*40, my = Math.min(a[1], z[1]) + Math.abs(a[1] - z[1])*.55 - Math.random()*14;
      d.animate([{ transform: `translate(${a[0]}px,${a[1]}px) scale(.5)`, opacity: 0 }, { transform: `translate(${a[0]}px,${a[1] - 4}px) scale(1)`, opacity: 1, offset: .15 }, { transform: `translate(${mx}px,${my}px) scale(.9)`, opacity: 1, offset: .6 }, { transform: `translate(${z[0]}px,${z[1]}px) scale(.3)`, opacity: .9 }], { duration: 620, easing: 'cubic-bezier(.5,0,.8,.6)' }).onfinish = () => d.remove();
    }, 260 + i*take/steps);
    const count = now => {
      const t = Math.min(1, Math.max(0, (now - start)/take)); st.mem = Math.round(from + (to - from)*t);
      if (!b.isConnected) { st.mem = to; return; }
      v.textContent = st.mem + '%'; fill.style.width = st.mem + '%';
      if (t < 1) return requestAnimationFrame(count);
      setTimeout(() => { b.classList.remove('pull'); b.classList.add('done'); mem.classList.add('freed'); }, calm.matches ? 0 : 420);
      setTimeout(() => { b.classList.remove('done'); delete b.dataset.on; }, 2900);
    };
    requestAnimationFrame(count);
  }

  root.addEventListener('click', e => {
    const b = e.target.closest('button'); if (!b) return;
    const d = b.dataset, again = q => { render(); $(q, center)?.focus({ preventScroll: true }); };
    if (d.tab) { const inside = center.contains(b); pick(d.tab); if (inside) center.querySelector(`.tools [data-tab="${d.tab}"],.rail [data-tab="${d.tab}"]`)?.focus({ preventScroll: true }); return; }
    if (d.view) { st.view = d.view === st.view ? 'list' : d.view; return again(`[data-view]`); }
    if (d.team) { st.team = d.team; st.view = 'list'; return again(`[data-team="${d.team}"]`); }
    if (d.bell) { const i = +d.bell; st.mute.has(i) ? st.mute.delete(i) : st.mute.add(i); return again(`[data-bell="${i}"]`); }
    if (d.min) { st.left = d.min*60; st.running = true; render(); center.querySelectorAll('[data-min]').forEach(x => x.classList.toggle('sel', x.dataset.min === d.min)); return; }
    if (d.rm) { st.notes.splice(+d.rm, 1); return render(); }
    if (d.clip) { const s = $('small', b); s.textContent = 'Copied'; s.classList.add('mint'); return; }
    if (d.do === 'boost') return boost(b);
    if (ACT[d.do]) { const inBar = barEl?.contains(b); ACT[d.do](); all.forEach(o => { if (o === u || o.tab === 'media') o.render(); if (o.hasBar) o.renderSides(); }); $(`[data-do="${d.do}"]`, inBar ? barEl : center)?.focus({ preventScroll: true }); u.onTab(u.tab, true); }
  });
  root.addEventListener('input', e => { if (e.target.type !== 'range') return; e.target.style.setProperty('--v', e.target.value + '%'); const o = e.target.parentElement.querySelector('output'); if (o) o.textContent = e.target.value + '%'; });
  root.addEventListener('submit', e => { e.preventDefault(); const i = $('.note-in', center), v = i.value.trim(); if (!v) return; st.notes.unshift(v); render(); $('.note-in', center).focus({ preventScroll: true }); });
  render(); renderSides(); all.push(u);
  return u;
}
const ACT = {
  play() { st.playing = !st.playing; }, next() { st.song = (st.song + 1)%3; st.at = 0; st.playing = true; }, prev() { st.song = (st.song + 2)%3; st.at = 0; st.playing = true; },
  less() { st.left = Math.max(60, st.left - 60); }, more() { st.left += 60; }, pause() { st.running = !st.running; }, clear() { st.alerts = []; },
};
setInterval(() => {
  if (document.hidden) return;
  if (st.playing) st.at += 1; if (st.running && st.left > 0) st.left -= 1;
  if (st.at >= SONGS[st.song][2]) { st.song = (st.song + 1)%3; st.at = 0; all.forEach(u => { if (u.tab === 'media') u.render(); }); }
  all.forEach(u => u.tick());
}, 1000);

// ---- the one on the ink: story.js says which screen, and what happens by itself once it has opened ----
const main = mount($('#stage'), { center: $('#center'), left: $('#left'), right: $('#right') });
const AT = { 2: 'media', 4: 'matches', 6: 'prayer', 8: 'phone', 9: 'media' };
let played = -1, timer;
export function showTab(k) { main.tools = k === 9; main.tab = AT[k]; Object.assign(st, { goal: 0, came: false, view: 'list', team: 'all' }); played = -1; main.render(); if (k === 9) main.renderSides(); }
export const tabNow = () => main.tab;
export function play(k) {
  if (k === played) return;
  played = k; clearTimeout(timer);
  if (k === 4) timer = setTimeout(main.goal, 1100);
  if (k === 8) timer = setTimeout(main.came, 1500);
}
