// Reference pictures of the page Notchy shows today, in a headless Edge with a stand-in bridge (the
// running Notchy is never touched): node ref.mjs <pages-dir> <out-dir>
// Writes backdrop.bgra (213 x 120, the glass's input), art.png (the cover), and per state <name>.png
// (transparent, 800 x 450: 640 x 360 at 125 %) and <name>.json (where everything sits, CSS px).
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { readFileSync, writeFileSync, mkdirSync, mkdtempSync } from 'node:fs';
import { join, extname } from 'node:path';
import { tmpdir } from 'node:os';

// With a third argument "motion" it writes only motion.txt: the island's values moment by moment while
// it opens, closes, and closes again before it has opened (app.rs tests against it). "prayer": only the
// Prayer tab, its alerts and the reminder cards. "timer": only the timer. "sound": only the Sound tab. "tabs": only tabs.txt, a tab switch as it runs.
const [pages, out, only] = process.argv.slice(2);
mkdirSync(out, { recursive: true });
const BW = 213, BH = 120;

// something with hard edges, colour and light: what the glass blurs
const bd = Buffer.alloc(BW * BH * 4);
for (let y = 0; y < BH; y++) for (let x = 0; x < BW; x++) {
  const o = (y * BW + x) * 4;
  let [r, g, b] = [40 + x * 0.8, 70 + y * 1.1, 150 - x * 0.4];
  if (x > 60 && x < 110 && y > 20 && y < 70) [r, g, b] = [240, 240, 236];
  if (x > 130 && x < 190 && y > 45 && y < 100) [r, g, b] = [200, 60, 40];
  if (y < 10) [r, g, b] = [28, 28, 32];
  bd[o] = b; bd[o + 1] = g; bd[o + 2] = r; bd[o + 3] = 255;
}
writeFileSync(join(out, 'backdrop.bgra'), bd);

const mock = `<script>(() => {
  const RealDate = Date, T = new RealDate(2026, 11, 23, ...(window.__at || [21, 41, 7])).getTime();
  window.Date = class extends RealDate { constructor(...a) { super(...(a.length ? a : [T])); } static now() { return T; } };
  const cbs = {};
  const later = (v) => Promise.resolve(v);
  const F = ${readFileSync(join(process.env.APPDATA, 'notchy', 'features.json'), 'utf8')};
  const group = () => new Proxy({}, { get: () => () => later(null) });
  window.nova = new Proxy({ apps: group(), shelf: group(), system: group(), downloads: group(), features: () => later(F),
    audioApps: () => later(window.__apps || []), audioDevices: () => later({ out: [{ id: '1', name: 'Speakers (Realtek(R) Audio)', on: true }, { id: '2', name: 'Headphones (AirPods Pro)', on: false }], mic: [{ id: '3', name: 'Microphone Array (Intel Smart Sound Technology for Digital Microphones)', on: true }, { id: '4', name: 'Headset', on: false }] }),
    lyrics: () => later(window.__lyrics ? { syncedLyrics: window.__lyrics } : null) }, {
    get: (t, k) => k in t ? t[k] : typeof k === 'string' && k.startsWith('on') ? (cb) => (cbs[k] ||= []).push(cb) : () => later(null) });
  window.fire = (name, data) => (cbs[name] || []).forEach((cb) => cb(data));
})();</script>`;
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css' };
const server = createServer((q, s) => {
  try {
    const p = new URL(q.url, 'http://x').pathname;
    let body = readFileSync(join(pages, p));
    if (p === '/index.html') body = body.toString('utf8').replace(/<meta http-equiv="Content-Security-Policy"[^>]*>/, '').replace('<head>', '<head>' + mock);
    s.writeHead(200, { 'content-type': TYPES[extname(p)] || 'application/octet-stream' });
    s.end(body);
  } catch { s.writeHead(404); s.end(); }
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const PORT = 9357;
const edge = spawn('C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', ['--headless=new', '--force-device-scale-factor=1.25', `--remote-debugging-port=${PORT}`, `--user-data-dir=${mkdtempSync(join(tmpdir(), 'notchy-ref-'))}`, '--no-first-run', ...(only === 'sound' || only === 'notes' ? [] : ['--hide-scrollbars']), 'about:blank'], { stdio: 'ignore' });

let t;
for (let i = 0; i < 60 && !t; i++) {
  await new Promise((r) => setTimeout(r, 250));
  try { t = (await (await fetch(`http://127.0.0.1:${PORT}/json`)).json()).find((x) => x.type === 'page'); } catch {}
}
const ws = new WebSocket(t.webSocketDebuggerUrl);
await new Promise((r) => ws.addEventListener('open', r));
let id = 0;
const waiting = new Map();
ws.addEventListener('message', (e) => { const m = JSON.parse(e.data); if (waiting.has(m.id)) { waiting.get(m.id)(m); waiting.delete(m.id); } });
const call = (method, params = {}) => new Promise((r) => { const n = ++id; waiting.set(n, r); ws.send(JSON.stringify({ id: n, method, params })); });
const js = async (expression) => {
  const r = await call('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  if (r.result?.exceptionDetails) console.log('JS ERROR', r.result.exceptionDetails.exception?.description, expression.slice(0, 80));
  return r.result?.result?.value;
};
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const DUMP = `(() => {
  const res = [];
  const walk = (el, op) => {
    const s = getComputedStyle(el);
    if (s.display === 'none' || s.visibility === 'hidden') return;
    op *= +s.opacity;
    if (op === 0) return;
    const r = el.getBoundingClientRect();
    const o = { el: el.tagName.toLowerCase() + (el.id ? '#' + el.id : '') + (typeof el.className === 'string' && el.className ? '.' + el.className.trim().split(/\\s+/).join('.') : ''), x: +r.x.toFixed(3), y: +r.y.toFixed(3), w: +r.width.toFixed(3), h: +r.height.toFixed(3) };
    if (op !== 1) o.op = op;
    if (s.backgroundColor !== 'rgba(0, 0, 0, 0)') o.bg = s.backgroundColor;
    if (s.backgroundImage !== 'none') o.bgi = s.backgroundImage;
    if (s.boxShadow !== 'none') o.sh = s.boxShadow;
    if (s.borderRadius !== '0px') o.br = s.borderRadius;
    if (s.transform !== 'none') o.tf = s.transform;
    if (s.filter !== 'none') o.fl = s.filter;
    const text = [...el.childNodes].filter((n) => n.nodeType === 3 && n.data.trim());
    if (text.length) {
      const g = document.createRange(); g.selectNodeContents(text[0]); const q = g.getBoundingClientRect();
      o.text = text[0].data.trim(); o.tx = [q.x, q.y, q.width, q.height].map((v) => +v.toFixed(3));
      o.font = [s.fontFamily.slice(0, 40), s.fontSize, s.fontWeight, s.letterSpacing, s.fontVariantNumeric].join(' | '); o.color = s.color;
    } else if (el.tagName === 'svg') { o.color = s.color; o.stroke = s.strokeWidth; o.svg = el.innerHTML.slice(0, 60); }
    res.push(o);
    if (el.tagName !== 'svg') for (const c of el.children) walk(c, op);
  };
  walk(document.getElementById('island'), 1);
  return JSON.stringify(res, null, 0).replace(/},{/g, '},\\n{');
})()`;

const times = (fajr, sunrise, dhuhr, asr, maghrib, isha) => ({ imsak: '05:07', fajr, sunrise, dhuhr, asr, maghrib, isha });
const day = (date, t, hijri) => ({ date, times: t, tz: 'Africa/Cairo', hijri, hijriMonth: 7, method: 'Egyptian General Authority of Survey' });
const prayerData = { city: 'Giza', today: day('2026-12-23', times('05:16', '06:48', '11:54', '14:43', '17:01', '18:24'), '14 رجب 1448'), tomorrow: day('2026-12-24', times('05:17', '06:49', '11:55', '14:44', '17:01', '18:24'), '15 رجب 1448') };
async function fresh(lyrics, at) {
  await call('Page.addScriptToEvaluateOnNewDocument', { source: `window.__lyrics = ${JSON.stringify(lyrics || '')}; window.__at = ${JSON.stringify(at || null)};` });
  await call('Page.navigate', { url: `http://127.0.0.1:${server.address().port}/index.html` });
  await sleep(1200);
  await js(`fire('onAnchor', { x: 320, y: 0, docked: true, vertical: false, side: 'right' }); fire('onWeather', { city: 'Giza', temp: 17, code: 1, isDay: false, hi: 21, lo: 12 });
    (async () => { const b = Uint8Array.from(atob('${bd.toString('base64')}'), (c) => c.charCodeAt(0)); for (let i = 0; i < 1; i++) fire('onBackdrop', { w: ${BW}, h: ${BH}, bgra: b }); })()`);
  await sleep(700);
}
async function shot(name) {
  await sleep(1100);
  // drawn afresh: what was drawn while it still grew is kept blurry by the browser
  await js(`{ const i = document.getElementById('island'); i.style.display = 'none'; i.offsetHeight; i.style.display = ''; } void 0`);
  await sleep(300);
  // everything moving held at its first instant (the wave), everything finishing finished
  await js(`document.getAnimations().forEach((a) => { if (a.effect.getComputedTiming().iterations === Infinity) { a.pause(); a.currentTime = 0; } else a.finish(); }); void 0`);
  await sleep(250);
  const r = await call('Page.captureScreenshot', { format: 'png' });
  writeFileSync(join(out, `${name}.png`), Buffer.from(r.result.data, 'base64'));
  writeFileSync(join(out, `${name}.json`), await js(DUMP));
  console.log('shot', name);
}

await call('Page.enable');
// the scale is the browser's own (as in WebView2), not emulated: emulation rounds boxes differently
await call('Emulation.setDeviceMetricsOverride', { width: 640, height: 360, deviceScaleFactor: 0, mobile: false });
await call('Emulation.setDefaultBackgroundColorOverride', { color: { r: 0, g: 0, b: 0, a: 0 } });

const ART = `(() => { const c = document.createElement('canvas'); c.width = c.height = 300; const x = c.getContext('2d'); const g = x.createLinearGradient(0, 0, 300, 300); g.addColorStop(0, '#ff7a59'); g.addColorStop(1, '#43207a'); x.fillStyle = g; x.fillRect(0, 0, 300, 300); x.fillStyle = '#ffd98a'; x.beginPath(); x.arc(200, 110, 55, 0, 7); x.fill(); x.fillStyle = '#1b1035'; x.fillRect(0, 210, 300, 90); return c.toDataURL('image/png').split(',')[1]; })()`;
const song = (o) => `window.__m = { has: true, title: 'Blinding Lights', artist: 'The Weeknd', album: 'After Hours', app: 'Spotify.exe', playing: true, pos: 83, dur: 200, vol: .4, muted: false, bright: 60, ...${JSON.stringify(o)} };
  if (__m.thumb !== '') __m.thumb = window.__art; window.mediaPos = () => __m.pos; fire('onMedia', __m); state.peekUntil = 0; render();`;

if (only === 'tabs') {
  // the box under the tabs is steered from script every frame, so this one is read while it runs
  await fresh();
  await js(`fire('onHover', true)`); await sleep(1500);
  const rows = await js(`new Promise((done) => {
    const rows = [], tabs = ['media', 'prayer'].map((n) => document.querySelector('.topbar .tab[data-tab=' + n + ']')), q = (s) => document.querySelector(s);
    let t0 = 0;
    const read = () => {
      const now = document.timeline.currentTime;
      const view = getComputedStyle(q('.view.active')), thumb = getComputedStyle(q('.seg-thumb'));
      const name = (b) => { const s = getComputedStyle(b.querySelector('span')); return [b.querySelector('span').getBoundingClientRect().width, s.opacity, parseFloat(getComputedStyle(b).columnGap)]; };
      rows.push([+(now - t0).toFixed(2), new DOMMatrix(thumb.transform).e, parseFloat(thumb.width), ...name(tabs[0]), ...name(tabs[1]), view.opacity, new DOMMatrix(view.transform).f].join(' '));
      if (now - t0 < 900) requestAnimationFrame(read); else done(rows.join('\\n'));
    };
    requestAnimationFrame(() => { t0 = document.timeline.currentTime; selectTab('prayer'); requestAnimationFrame(read); });
  })`);
  writeFileSync(join(out, 'tabs.txt'), rows + '\n');
  ws.close(); edge.kill(); server.close();
  process.exit(0);
}

if (only === 'motion') {
  // each transition held at the same moment, and read
  const at = (name, ms) => js(`(() => {
    const moving = document.getAnimations().filter((a) => a instanceof CSSTransition);
    moving.forEach((a) => { a.pause(); a.currentTime = ${ms}; });
    const s = (q) => getComputedStyle(document.querySelector('#island' + q));
    const layer = (q) => { const l = s(q); return [l.opacity, (l.filter.match(/blur\\((.*?)px/) || [0, 0])[1], new DOMMatrix(l.transform).a].join(' '); };
    const tint = s(' .tint').backgroundColor.match(/[\\d.]+/g).map(Number);
    const shadow = s(' .clip').boxShadow.match(/0px (-?[\\d.]+)px/);
    return ['${name}', ${ms}, parseFloat(s('').width), parseFloat(s('').height), parseFloat(s(' .clip').borderBottomLeftRadius),
      (6 - parseFloat(shadow[1])) / 5, tint[3] ?? 1, s(' .glow').opacity, layer(' .l-compact'), layer(' .l-expanded')].join(' ');
  })()`);
  const settle = async () => { await js(`document.getAnimations().forEach((a) => a instanceof CSSTransition && a.finish()); void 0`); await sleep(300); };
  const rows = [];
  await fresh();
  await js(`window.__art = ''; void 0`); await js(song({})); await sleep(1100);
  await js(`fire('onHover', true)`);
  for (const ms of [0, 40, 80, 120, 160, 200, 260, 320, 400, 500, 700]) rows.push(await at('open', ms));
  await settle();
  await js(`fire('onHover', false)`); await sleep(260); // the page waits 160 ms before it closes
  for (const ms of [0, 40, 80, 120, 160, 200, 260, 320, 400, 500]) rows.push(await at('close', ms));
  await settle();
  await js(`fire('onHover', true)`); await at('open', 200);
  // held as it starts: turned back, the fade is over in under 100 ms
  await js(`new Promise((r) => { fire('onHover', false); setTimeout(() => { document.getAnimations().forEach((a) => a.pause()); r(); }, 165); })`);
  for (const ms of [0, 40, 80, 120, 160, 200, 260, 320, 400, 500]) rows.push(await at('back', ms));
  writeFileSync(join(out, 'motion.txt'), rows.join('\n') + '\n');
  ws.close(); edge.kill(); server.close();
  process.exit(0);
}

// the Prayer tab, its two alerts, and the cards (a made-up place)
async function prayer() {
  const tab = async (at) => { await fresh('', at); await js(`fire('onPrayer', ${JSON.stringify(prayerData)}); selectTab('prayer'); fire('onHover', true)`); };
  await tab(); await shot('prayer-night');
  await tab([12, 30, 0]); await shot('prayer-day');
  await js(`document.getElementById('pr-alerts').click()`); await shot('prayer-off');
  Object.assign(data.today, { hijriMonth: 9, hijri: '14 رمضان 1448' }); Object.assign(data.tomorrow, { hijriMonth: 9 });
  await tab([12, 30, 0]); await shot('prayer-ramadan');
  Object.assign(data.today, { hijriMonth: 7, hijri: '14 رجب 1448' });
  await fresh(); await js(`selectTab('prayer'); fire('onHover', true)`); await shot('prayer-loading');
  for (const [name, at] of [['toast-prayer', [18, 24, 5]], ['toast-soon', [14, 33, 30]]]) {
    await fresh('', at); await js(`fire('onPrayer', ${JSON.stringify(prayerData)})`); await shot(name);
  }
  await fresh();
  for (const kind of ['ayah', 'dhikr', 'dua']) {
    // the first short one and the longest one of each kind
    for (const which of ['short', 'long']) {
      const item = await js(`(() => { const all = REMINDERS.filter((r) => r.kind === '${kind}'); return '${which}' === 'short' ? all[0] : all.reduce((a, b) => (b.text.length > a.text.length ? b : a)); })()`);
      await js(`document.fonts.load('26px "Nova Quran"').then(() => showCard(${JSON.stringify(item)}))`);
      await shot(`card-${kind}-${which}`);
    }
  }
  // letters the Qur'an font doesn't have
  for (const [name, has] of [['card-other-1', 'ﷺ'], ['card-other-2', 'آت']]) {
    const item = await js(`REMINDERS.find((r) => !r.quran && r.kind !== 'ayah' && r.text.includes('${has}'))`);
    await js(`showCard(${JSON.stringify(item)})`);
    await shot(name);
  }
}
// the Timer tab, the notch while it runs, its end, and countdowns (made-up ones)
async function timer() {
  const open = `selectTab('timer'); fire('onHover', true);`;
  const run = (min, left, phase, on = true) => `setTimer(${min}, ${phase ? `'${phase}'` : null}); Object.assign(state.timer, { remaining: ${left}, endAt: Date.now() + ${left} * 1000, running: ${on} }); drawTimer(); render();`;
  await fresh(); await js(open); await shot('timer-empty');
  await js(run(25, 1500, null, false)); await shot('timer-ready');
  await js(run(10, 437, null)); await shot('timer-running');
  await js(run(10, 437, null, false)); await shot('timer-paused');
  await js(run(120, 5400, null)); await shot('timer-long');
  await js(run(25, 1031, 'focus')); await shot('timer-focus');
  await js(run(5, 200, 'break')); await shot('timer-break');
  await js(`fire('onHover', false)`); await shot('compact-break');
  await js(run(25, 1031, 'focus')); await shot('compact-focus');
  await js(run(120, 5400, null)); await shot('compact-timer');
  await js(`document.getElementById('tm-reset').click(); showToast('done', 'Timer Done', '', 0, 30000)`); await shot('toast-done');
  await js(`showToast('done', 'Focus 1 done', 'Break 5 min', 0, 30000)`); await shot('toast-focus');
  await js(`localStorage.setItem('my-countdowns', JSON.stringify([{ name: 'امتحان الفيزياء', date: '2026-12-24' }, { name: 'A trip with a long name', date: '2027-01-15' }, { name: 'Exam', date: '2027-03-01' }]))`);
  await fresh(); await js(open); await shot('timer-countdowns');
  await js(`localStorage.removeItem('my-countdowns')`);
}
// the Sound tab, its two lists, and the microphone muted (made-up apps and devices)
async function sound() {
  const apps = (l) => `window.__apps = ${JSON.stringify(l)}; void 0`;
  const open = `selectTab('sound'); fire('onHover', true)`;
  await fresh(); await js(`window.__art = ''; void 0`); await js(song({ has: false })); await js(apps([{ pid: 1, name: 'Chrome', vol: .8, muted: false }, { pid: 2, name: 'Spotify', vol: .35, muted: false }, { pid: 3, name: 'A long app name', vol: 1, muted: true }]));
  await js(open); await sleep(800); await shot('sound');
  await js(`document.querySelector('#cc-sound .cc-pick-btn').click()`); await shot('sound-out');
  await js(`document.querySelector('#cc-mic .cc-pick-btn').click()`); await shot('sound-mic');
  await js(`document.querySelector('#cc-mic .cc-pick-btn').click()`);
  await js(apps(Array.from({ length: 7 }, (_, i) => ({ pid: 10 + i, name: 'App ' + (i + 1), vol: (i + 1) / 7, muted: false })))); await sleep(3500); await shot('sound-many');
  await fresh(); await js(`window.__art = ''; void 0`); await js(song({ has: false, muted: true })); await js(`fire('onMicMuted', { on: true })`); await js(open); await sleep(800); await shot('sound-quiet');
  await js(`fire('onHover', false)`); await shot('idle-mic');
  await js(`window.__art = '${await js(ART)}'; void 0`); await js(song({})); await js(`state.toastUntil = 0; render()`); await shot('compact-mic');
  for (const [name, o] of [['toast-vol', { vol: .8 }], ['toast-vol-low', { vol: .2 }], ['toast-vol-mute', { muted: true }]]) { await js(song(o)); await js(`state.toastUntil = Date.now() + 1e6; render()`); await shot(name); }
  await js(`fire('onMicMuted', { on: false, key: true })`); await js(`state.toastUntil = Date.now() + 1e6; render()`); await shot('toast-mic-on');
  await js(`fire('onMicMuted', { on: true, key: true })`); await js(`state.toastUntil = Date.now() + 1e6; render()`); await shot('toast-mic-off');
}
// the System tab: usual numbers, busy ones, no graphics card or brightness, the mic and the camera used
async function system() {
  const open = `selectTab('system'); fire('onHover', true)`;
  const batt = (o) => `navigator.getBattery = () => Promise.resolve(Object.assign(new EventTarget(), ${JSON.stringify(o)}))`;
  const go = async (name, { stats, gpu, bright, pv }) => {
    await fresh(); await js(`window.__art = ''; void 0`); await js(song({ has: false, bright }));
    await js(`fire('onStats', ${JSON.stringify(stats)})`); if (gpu) await js(`fire('onGpu', ${JSON.stringify(gpu)})`);
    if (pv) await js(`fire('onPrivacy', ${JSON.stringify(pv)})`);
    await js(`$('#cc-bat').textContent='76%'; $('#cc-bat-bar').style.width='76%'; $('#cc-bat-sub').textContent='${name === 'system' ? 'charging' : 'on battery'}'`);
    await js(open); await sleep(1500); await shot(name);
  };
  await go('system', { stats: { cpu: .23, ram: .61, ramUsed: 9.8e9, ramTotal: 16e9, rx: 2.5e6, tx: 1500, ping: 42 }, gpu: { load: 12, temp: 54 }, bright: 60 });
  await go('system-busy', { stats: { cpu: .95, ram: .78, ramUsed: 12.5e9, ramTotal: 16e9, rx: 45e6, tx: 250000, ping: 180 }, gpu: { load: 99, temp: 88 }, bright: 100, pv: { mic: ['Zoom'], cam: [] } });
  await js(`fire('onHover', false)`);
  const held = async (what, name) => { await js(what); await js(`state.toastUntil = Date.now() + 1e6; render()`); await shot(name); };
  await held(`fire('onPrivacy', { mic: [], cam: [] }); fire('onPrivacy', { mic: ['Zoom'], cam: [] })`, 'toast-mic-used');
  await held(`fire('onPrivacy', { mic: [], cam: [] }); fire('onPrivacy', { mic: [], cam: ['Zoom'] })`, 'toast-cam-used');
  await held(`fire('onPrivacy', { mic: [], cam: [] }); showToast('gpu-hot', 'The graphics card is hot: 88°C', '99%', 0, 6000)`, 'toast-hot');
  await held(`showToast('bright', '', '70%', .7, 1600)`, 'toast-bright');
  await js(`state.toastUntil = 0; fire('onPrivacy', { mic: ['Zoom'], cam: ['Zoom'] }); state.toastUntil = 0; render()`); await shot('idle-used');
  await js(`fire('onMicMuted', { on: true }); state.toastUntil = 0; render()`); await shot('idle-used-mic');
  await js(`window.__art = '${await js(ART)}'; void 0`); await js(song({})); await js(`state.toastUntil = 0; render()`); await shot('compact-used-mic');
  await js(`fire('onMicMuted', { on: false }); state.toastUntil = 0; render()`); await shot('compact-used');
  await go('system-plain', { stats: { cpu: .05, ram: .5, ramUsed: 8e9, ramTotal: 16e9, rx: 20, tx: 20, ping: null }, bright: -1, pv: { mic: ['Zoom'], cam: ['Camera'] } });
}
// the Notes and Clipboard tabs, full and empty, a long clip open, and the form of a new countdown
async function notes() {
  const texts = ['Buy the cable for the monitor', 'اشتري هدية يوم الجمعة', 'A longer note that does not fit in one line of the island, so it ends with three dots', 'Call the bank', 'Room 12'];
  const go = async (tab, more = '') => { await fresh(); await js("window.__art = ''; void 0"); await js(song({ has: false })); if (more) await js(more); await js(`selectTab('${tab}'); fire('onHover', true)`); await sleep(1200); };
  await go('notes'); await shot('notes-empty');
  await js(`localStorage.setItem('my-notes', '${JSON.stringify(texts.map((text) => ({ text, at: 1 })))}')`);
  await go('notes'); await shot('notes');
  await js("$('#nt-text').focus({ preventScroll: true }); $('#nt-text').value = 'Milk and bread'; void 0"); await sleep(200); await shot('notes-typing');
  await js("localStorage.removeItem('my-notes')");
  await go('clip', "fire('onClipboard', [])"); await shot('clip-empty');
  const clips = [{ text: 'Pinned address, 12 Main Street', pinned: true, long: false, chars: 30 }, { text: texts[2], pinned: false, long: false, chars: 84 }, { text: 'First line\nSecond line\nThird line', pinned: false, long: true, chars: 33 }, { text: texts[1], pinned: false, long: false, chars: 21 }];
  await go('clip', `fire('onClipboard', ${JSON.stringify(clips)})`); await shot('clip');
  await js("document.querySelectorAll('.clip-row')[2].querySelector('[data-act=full], .clip-tools button').click()"); await sleep(400); await shot('clip-full');
  await go('timer'); await js("$('.cd-add').click()"); await sleep(500); await shot('timer-form');
  await js("document.querySelector('.cd-form').name.value = 'Exam'; document.querySelector('.cd-form').date.value = '2027-01-15'; void 0"); await sleep(200); await shot('timer-form-filled');
}
// the other alerts, other apps' notifications and the next song's banner (made-up words)
async function toasts() {
  const notify = readFileSync(new URL('../../nova-app/src/main.rs', import.meta.url), 'utf8').match(/APP_NOTIFY_JS: &str = r#"([\s\S]*?)"#;/)[1];
  await fresh(); await js("window.__art = ''; void 0"); await js(song({ has: false }));
  const go = async (name, what, more = '') => { await js(`state.toastUntil = 0; render(); ${what}; state.toastUntil = Date.now() + 1e6; render(); ${more}`); await shot('toast-' + name); };
  await go('charging', "showToast('charging', 'Charging', '76%', .76)");
  await go('battery', "showToast('battery', 'On Battery', '55%', .55)");
  await go('low', "showToast('low', 'Low Battery', '20%', .2)");
  await go('kbd', "showToast('kbd', 'العربية', 'ع', 0)");
  await go('kbd-en', "showToast('kbd', 'English', 'EN', 0)");
  await go('caps', "showToast('caps', 'Caps Lock', 'On', 0); $('.l-toast').classList.add('on')");
  await go('caps-off', "showToast('caps', 'Caps Lock', 'Off', 0)");
  await go('net-off', "island.classList.add('net-down'); showToast('net-off', 'Internet lost', '', 0)");
  await go('net-slow', "island.classList.remove('net-down'); showToast('net-off', 'Internet is slow', '245 ms', 0)");
  await go('net-on', "showToast('net-on', 'Back online', 'after 3 min', 0)");
  await go('url', "showToast('clip-url', 'example.com', 'Open', 0)");
  await go('color', "island.style.setProperty('--sw', '#ff7a59'); showToast('clip-color', '#ff7a59', '', 0)");
  await go('math', "showToast('clip-math', '12*4+1 =', '49', 0)");
  await go('text', "showToast('clip-text', '1,250 words', '7,400 chars', 0)");
  const art = await js(ART);
  await go('shot', `$('.t-shot').src = 'data:image/png;base64,${art}'; showToast('shot', 'Screenshot copied', '', 0)`);
  const note = (o) => `(${notify})(${JSON.stringify({ id: 1, app: 'WhatsApp', title: 'Sara', body: 'See you at seven', more: 0, icon: 'data:image/png;base64,' + art, rgb: [37, 211, 102], ...o })})`;
  await go('app', note({}));
  await go('app-ar', note({ title: 'سارة', body: 'أشوفك الساعة سبعة', more: 2 }));
  await go('app-long', note({ body: 'This message is much longer than the island is wide, so it moves slowly from its start to its end while it is read' }));
  await go('app-full', note({ body: 'This message is much longer than the island is wide, so it moves slowly from its start to its end while it is read' }), "setTimeout(() => island.classList.add('note-full'), 400)");
  await go('missed', "showToast('appnote', '3 notifications while you focused', 'Show', 0); $('.l-toast').classList.add('noicon')");
  await fresh(); await js(`window.__art = '${art}'; void 0`); await js(song({})); await js("state.peekUntil = Date.now() + 1e6; render()"); await shot('peek');
  // what came while one focused, at the top of the Clipboard tab
  const clips = ['Pinned address, 12 Main Street', 'Call the bank', 'Room 12', 'Milk and bread'].map((text, i) => ({ text, pinned: !i, long: false, chars: text.length }));
  await fresh(); await js("window.__art = ''; void 0"); await js(song({ has: false }));
  await js(`fire('onClipboard', ${JSON.stringify(clips)})`);
  await js("island.classList.add('focus-on'); focusHold({ id: 1, app: 'WhatsApp', title: 'Sara', body: 'See you at seven' }); focusHold({ id: 2, app: 'Outlook', title: 'Weekly report', body: 'The numbers for this week are ready for you to read before the meeting' }); island.classList.remove('focus-on'); void 0");
  await sleep(200); await js("state.toastUntil = 0; state.toastAction = null; selectTab('clip'); fire('onHover', true)"); await sleep(1200); await shot('clip-missed');
  await js("document.querySelector('.nt-missed').click()"); await sleep(400); await shot('clip-missed-open');
}
// the island lower on the screen (8 px down in its window), and on the screen's sides
async function places() {
  const at = (side, y = 180) => js(`fire('onAnchor', ${JSON.stringify(side ? { x: side === 'left' ? 0 : 640, y, docked: false, vertical: true, side } : { x: 320, y: 8, docked: false, vertical: false, side: 'right' })})`);
  const setArt = `window.__art = ${ART}; void 0`;
  await fresh(); await at(); await shot('float-idle');
  await js(setArt); await js(song({})); await js(`fire('onHover', true)`); await shot('float-open');
  await fresh(); await at('left');
  await js(`fire('onStats', { cpu: .12, ram: .57, rx: 0, tx: 0 }); fire('onPrayer', ${JSON.stringify(prayerData)})`);
  await shot('side-idle');
  await at('right'); await shot('side-idle-right');
  await js(setArt); await js(song({})); await shot('side-compact');
  await js(`fire('onHover', true)`); await shot('side-open'); await js(`fire('onHover', false)`);
  await js(`showToast('vol', '', '40%', .4, 30000)`); await shot('side-vol');
  await js(`showToast('prayer', 'حان الآن موعد صلاة العشاء', '6:24 PM', 0, 30000)`); await shot('side-prayer');
  await fresh(); await at('left'); await js(`setTimer(120); Object.assign(state.timer, { remaining: 5400, endAt: Date.now() + 5400000, running: true }); drawTimer(); render();`); await shot('side-timer');
}
if (only === 'meet') {
  await fresh();
  await js(`showToast('meet', 'Design review', 'in 10 min', 0, 30000)`); await shot('toast-meet');
  await js(`showToast('meet-now', 'Design review', 'Join', 0, 30000); document.getElementById('island').classList.add('meet-flash')`); await shot('toast-meet-now');
  ws.close(); edge.kill(); server.close();
  process.exit(0);
}
if (only === 'themes') {
  await fresh();
  await js(`window.__art = ${ART}; void 0`); await js(song({})); await js(`fire('onHover', true)`);
  for (const theme of ['original', 'bakka', 'outline', 'midnight', 'forest', 'snow', 'cat', 'galaxy', 'aurora', 'ocean', 'nody', 'lava', 'retro', 'madar']) {
    await js(`applyFeatures({ ...state.features, theme: '${theme}' })`); await shot('theme-' + theme);
  }
  ws.close(); edge.kill(); server.close();
  process.exit(0);
}
if (only === 'places') {
  await places();
  ws.close(); edge.kill(); server.close();
  process.exit(0);
}
if (only === 'toasts') {
  await toasts();
  ws.close(); edge.kill(); server.close();
  process.exit(0);
}
if (only === 'notes') {
  await notes();
  ws.close(); edge.kill(); server.close();
  process.exit(0);
}
if (only === 'system') {
  await system();
  ws.close(); edge.kill(); server.close();
  process.exit(0);
}
if (only === 'sound') {
  await sound();
  ws.close(); edge.kill(); server.close();
  process.exit(0);
}
if (only === 'timer') {
  await timer();
  ws.close(); edge.kill(); server.close();
  process.exit(0);
}
if (only === 'prayer') {
  await prayer();
  ws.close(); edge.kill(); server.close();
  process.exit(0);
}

await fresh();
await shot('idle');
const art = await js(ART);
writeFileSync(join(out, 'art.png'), Buffer.from(art, 'base64'));
const setArt = `window.__art = '${art}'; void 0`;
await js(`fire('onHover', true)`);
await shot('open-empty');
await js(`fire('onHover', false)`);
await js(setArt); await js(song({}));
await shot('compact');
await js(`fire('onHover', true)`);
await shot('open-playing');
await js(song({ playing: false }));
await shot('open-paused');
await js(song({ thumb: '', title: 'A much longer song title that cannot fit on one line of the card', artist: 'Someone', app: 'Chrome' }));
await shot('open-long-noart');
await js(`fire('onRecording', true)`);
await js(song({}));
await shot('open-recording');

await fresh('[00:10.00] I been tryna call\n[01:20.00] I said, ooh, I am blinded by the lights\n[01:30.00] No, I can not sleep');
await js(setArt); await js(song({})); await js(`fire('onHover', true)`);
await shot('open-lyrics');
await js(`fire('onHover', false)`);
await js(`fire('onAnchor', { x: 320, y: 0, docked: true, vertical: false, side: 'right', addr: 'line' })`);
await shot('line');
await prayer();
await timer();
await sound();
await system();
await notes();
await toasts();
await places();

ws.close(); edge.kill(); server.close();
process.exit(0);
