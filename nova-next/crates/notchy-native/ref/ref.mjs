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
// it opens, closes, and closes again before it has opened (app.rs tests against it).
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
  const RealDate = Date, T = new RealDate(2026, 11, 23, 21, 41, 7).getTime();
  window.Date = class extends RealDate { constructor(...a) { super(...(a.length ? a : [T])); } static now() { return T; } };
  const cbs = {};
  const later = (v) => Promise.resolve(v);
  const F = ${readFileSync(join(process.env.APPDATA, 'notchy', 'features.json'), 'utf8')};
  const group = () => new Proxy({}, { get: () => () => later(null) });
  window.nova = new Proxy({ apps: group(), shelf: group(), system: group(), downloads: group(), features: () => later(F),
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
const edge = spawn('C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', ['--headless=new', '--force-device-scale-factor=1.25', `--remote-debugging-port=${PORT}`, `--user-data-dir=${mkdtempSync(join(tmpdir(), 'notchy-ref-'))}`, '--no-first-run', '--hide-scrollbars', 'about:blank'], { stdio: 'ignore' });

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

async function fresh(lyrics) {
  await call('Page.addScriptToEvaluateOnNewDocument', { source: `window.__lyrics = ${JSON.stringify(lyrics || '')};` });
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

ws.close(); edge.kill(); server.close();
process.exit(0);
