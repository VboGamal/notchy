// A small screen to try the notch on: drag it to any edge, open it there, or make it a thin line.
// Sizes are the app's own (its pixels / 10 = em here): closed 208x30, on a side 44x136,
// beside a browser a 6x110 handle, the thin line 120x4.
import { mount, crest } from './notch.js';

const $ = (q, el = document) => el.querySelector(q);
const desk = $('#desk'), thin = $('#thin');
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const skin = '<i class="rim"></i><i class="gl"></i>';
const keys = [13, 14, 13, 12].map((n, y) => Array.from({ length: n }, (_, x) => `<rect x="${(x*100/n + .35).toFixed(2)}" y="${y*6 + .4}" width="${(100/n - .7).toFixed(2)}" height="5.1" rx=".8"/>`).join('')).join('') + [[.35, 20], [21, 57], [78.6, 21]].map(([x, w]) => `<rect x="${x}" y="24.4" width="${w}" height="5.1" rx=".8"/>`).join('');
const GAME = `<div class="game" aria-hidden="true"><div class="land"><i></i><svg viewBox="0 0 104 30" preserveAspectRatio="none"><path d="M0 30V17l9-6 8 7 12-11 11 12 9-6 13 9 12-8 12 9 9-5 9 5v7z" fill="#8a3b62"/><path d="M0 30v-7l14-5 15 7 16-6 17 7 18-6 24 6v4z" fill="#4d2350"/></svg></div><div class="ground"><i class="road"></i></div>
  <svg class="car" viewBox="0 0 120 64"><ellipse cx="60" cy="58" rx="56" ry="6" fill="#0007"/><path d="M12 30q3-7 12-8l10-13q3-4 9-4h34q6 0 9 4l10 13q9 1 12 8l2 17q0 5-5 5H15q-5 0-5-5z" fill="#1fae7c"/><path d="M39 11h42l8 12H31z" fill="#0c2530"/><path d="M14 31h24v6H14zM82 31h24v6H82z" fill="#ff5a4d"/><path d="M42 38h36v7H42z" fill="#eafff6"/><path d="M14 50h20v9H14zM86 50h20v9H86z" fill="#14181b"/><path d="M20 17h80v3H20z" fill="#0d7a56"/></svg>
  <p class="hud"><b>214</b>km/h</p><p class="hud lap">Lap <b>2</b>/3</p></div><p class="fps" aria-label="144 frames a second, graphics 64 degrees, processor 91 degrees"><b><em>144</em> FPS</b><b>GPU <i>64°</i></b><b>CPU <u>91°</u></b></p>`;
desk.innerHTML = `<svg class="lenses" width="0" height="0" aria-hidden="true">${['isle', 'wing', 'card'].map(n => `<filter id="lens-${n}" x="0" y="0" width="100%" height="100%" color-interpolation-filters="sRGB"><feImage result="map" x="0" y="0" preserveAspectRatio="none"/><feDisplacementMap in="SourceGraphic" in2="map" xChannelSelector="R" yChannelSelector="G"/></filter>`).join('')}</svg>
<div class="laptop"><div class="lid"><i class="cam"></i><div class="screen">
  <div class="wall"></div>
  <div class="win"><div class="tabs"><i></i><b>Coffee at home</b><i></i><i></i></div><div class="addr"><span>example.com/coffee</span></div>
    <article><h4>Three ways to make coffee at home</h4><p>From the easiest to the slowest, with what each one needs and how long it takes.</p><div class="pic"></div><p>Start with fresh water and a clean pot. Warm the cup first: it costs half a minute and keeps the drink hot to the end.</p><p>Measure once with a scale. After a week your hand knows the amount, and the scale can go back into the drawer.</p><p>Grind just before you pour. The smell you notice then is the part that leaves first.</p></article></div>
  <div class="taskbar"><i></i><i></i><i></i><i></i><i></i></div>${GAME}
  <div class="piece wing">${skin}<section class="plate" id="d-left" aria-label="Your day"></section></div><div class="piece wing">${skin}<section class="plate" id="d-right" aria-label="Tools"></section></div>
  <div class="piece pop">${skin}<section class="plate" id="d-card" aria-label="The tool you chose"></section></div>
  <div class="isle">${skin}<button class="shut" aria-expanded="false" aria-label="Open Notchy"><span class="mini"></span><b>5:49 PM</b><span class="wave"><b></b><b></b><b></b><b></b><b></b></span></button>
    <section class="plate" id="d-center" aria-label="Notchy, open"></section><div class="dbar"></div><div class="news" role="status"></div></div>
</div></div><div class="deck"><div class="top"><svg viewBox="0 0 100 30" preserveAspectRatio="none" aria-hidden="true">${keys}</svg><i class="pad"></i></div><i class="lip"></i></div></div>`;
const screen = $('.screen', desk), isle = $('.isle', desk), shut = $('.shut', desk), center = $('#d-center'), left = $('#d-left'), right = $('#d-right'), card = $('#d-card'), barEl = $('.dbar', desk), laptop = $('.laptop', desk), news = $('.news', desk);
const wide = mount(center, { center }), sides = mount(right, { center: document.createElement('div'), left, right });
const low = mount({ addEventListener: (t, f) => [card, barEl].forEach(el => el.addEventListener(t, f)) }, { center: card, bar: barEl, tab: 'timer' });
sides.onTab = () => {};
// the two pieces and the bar choose the tab of the piece in the middle
right.addEventListener('click', e => { const t = e.target.closest('[data-tab]'); if (!t) return; wide.pick(t.dataset.tab); mark(right, t.dataset.tab); });
barEl.addEventListener('click', e => { const t = e.target.closest('[data-tab]'); if (!t) return; tool = tool === t.dataset.tab ? null : t.dataset.tab; mark(barEl, tool); put(); });
const mark = (el, tab) => el.querySelectorAll('[data-tab]').forEach(b => { b.classList.toggle('sel', b.dataset.tab === tab); b.setAttribute('aria-pressed', b.dataset.tab === tab); });
wide.onTab = t => { mark(right, t); put(); };

const places = { desk: { edge: 'top', at: .5 }, web: { edge: 'left', at: .5 } };
let mode = 'desk', says = null, open = false, drag = null, tool = null, W = 104, H = 60, em = 10, small = false, timer, leave;

// where it is and how big, in em: x, y of its corner, width, height and the four corners
function shape() {
  const p = places[mode], e = p.edge, side = e === 'left' || e === 'right', line = thin.checked && !open && !drag;
  const along = (len, max) => clamp(p.at*max - len/2, 0, max - len), base = H - 4.6;
  const box = (w, h, r) => side ? [e === 'left' ? 0 : W - w, clamp(p.at*base - h/2, 1, base - h - 1), w, h, e === 'left' ? [0, r, r, 0] : [r, 0, 0, r]]
    : e === 'top' ? [along(w, W), 0, w, h, [0, 0, r, r]] : [clamp(p.at*W - w/2, 1, W - w - 1), base - h - 1.2, w, h, [r, r, r, r]];
  if (says === 'game') return [(W - 20.8)/2, -4, 20.8, 3.2, [0, 0, 1.3, 1.3], 'flat'];
  if (says) { const w = small ? 36 : 46; return [(W - w)/2, 0, w, says === 'goal' ? 9.6 : 9, [0, 0, 3, 3], 'news']; }
  if (open) {
    if (side) return [...box(30, Math.min(45, base - 2), 3.6), 'side'];
    if (e === 'bottom') return [...box(small ? 37 : 62, 6, 3), 'bar'];
    const tall = wide.tab === 'matches', w = small ? 37 : 42, h = small ? 50 : tall ? 30 : 22.5;
    return [(W - w)/2, 0, w, h, [0, 0, 3, 3], 'wide'];
  }
  if (line) return [(W - 12)/2, 0, 12, .45, [0, 0, .25, .25], 'line'];
  if (mode === 'web' && side) return [...box(.7, 11, .35), 'line'];
  if (mode === 'web' && e === 'top') return [...box(12, .45, .25), 'line'];
  return side ? [...box(4.4, 13.6, 2.2), 'up'] : e === 'bottom' ? [...box(20.8, 3.2, 1.6), 'flat'] : [...box(20.8, 3.2, 1.3), 'flat'];
}
// ---- the glass edge: thick glass bends what is behind it, more and more towards the rim ----
// (a picture of which way and how far each point looks; only Chromium reads it, the others get a plain clear rim)
const bends = 'userAgentData' in navigator; desk.classList.toggle('bends', bends);
const calm = matchMedia('(prefers-reduced-motion: reduce)').matches, made = {};
function lens(name, w, h, r) {
  const key = [w, h, r, em.toFixed(2)].join(); if (!bends || made[name] === key) return; made[name] = key;
  const k = 3, cw = Math.round(w*k), ch = Math.round(h*k), deep = 2.6*k, cv = document.createElement('canvas'); cv.width = cw; cv.height = ch;
  const c = cv.getContext('2d'), img = c.createImageData(cw, ch), R = r.map(v => v*k);
  // no rim along the edge of the screen it is stuck to
  const x0 = !r[0] && !r[3] ? -99 : 0, x1 = !r[1] && !r[2] ? cw + 99 : cw, y0 = !r[0] && !r[1] ? -99 : 0;
  for (let y = 0, i = 0; y < ch; y++) for (let x = 0; x < cw; x++, i += 4) {
    const L = x + .5 - x0, T = y + .5 - y0, Ri = x1 - x - .5, B = ch - y - .5, rad = R[T < B ? (L < Ri ? 0 : 1) : (L < Ri ? 3 : 2)] + .01;
    let dx = L < Ri ? -1 : 1, dy = T < B ? -1 : 1, near = Math.min(L, Ri), far = Math.min(T, B), d;
    if (near < rad && far < rad) { const a = rad - near, b = rad - far, l = Math.hypot(a, b) || 1; d = rad - l; dx *= a/l; dy *= b/l; } else if (near < far) { d = near; dy = 0; } else { d = far; dx = 0; }
    const t = Math.max(0, 1 - Math.max(d, 0)/deep), m = t*t;
    img.data[i] = 128 - dx*m*127; img.data[i + 1] = 128 - dy*m*127; img.data[i + 2] = 128; img.data[i + 3] = 255;
  }
  c.putImageData(img, 0, 0);
  const f = document.getElementById('lens-' + name), im = f.firstChild;
  im.setAttribute('width', w*em); im.setAttribute('height', h*em); im.setAttribute('href', cv.toDataURL()); f.lastChild.setAttribute('scale', 7*em);
}
const set = (el, x, y, w, h) => { el.style.left = x*em + 'px'; el.style.top = y*em + 'px'; el.style.width = w*em + 'px'; el.style.height = h*em + 'px'; };
function put() {
  const [x, y, w, h, r, kind] = shape(), was = screen.dataset.kind, side = places[mode].edge;
  const grew = open && was !== kind;
  if (grew && (kind === 'side' || kind === 'wide')) {
    wide.slim = kind === 'side'; wide.tools = kind === 'wide' && small;
    center.classList.toggle('slim', wide.slim); center.classList.toggle('onright', side === 'right'); wide.render();
  }
  screen.dataset.kind = kind; screen.dataset.edge = side; desk.dataset.mode = mode;
  screen.classList.toggle('open', open); screen.classList.toggle('noted', kind === 'news'); screen.classList.toggle('gaming', says === 'game'); screen.classList.toggle('pulled', !!drag); screen.classList.toggle('pair', open && kind === 'wide' && !small);
  set(isle, x, y, w, h); isle.style.borderRadius = r.map(v => v + 'em').join(' ');
  if (open || says) lens('isle', w, h, r);
  if (open && kind !== 'bar') {
    center.style.width = w*em + 'px'; center.style.height = h*em + 'px'; center.style.setProperty('--f', (kind === 'side' ? 1 : w/(small ? 24.5 : 46)) + 'em');
  }
  // the pieces beside it wait behind it
  const gap = 1.1, sw = 25.4, mid = W/2 - sw/2;
  for (const [el, d] of [[left, -1], [right, 1]]) { const box = el.parentNode; set(box, mid, 0, sw, 22.5); box.style.setProperty('--out', d*(21 + gap + sw/2)*em + 'px'); }
  const bw = small ? 37 : 42, up = open && kind === 'bar' && tool;
  const bh = small ? 24 : tool === 'sound' || tool === 'system' ? 22 : 20;
  lens('wing', sw, 22.5, [0, 0, 2.6, 2.6]); lens('card', bw, bh, [2.6, 2.6, 2.6, 2.6]);
  set(card.parentNode, clamp(x + w/2 - bw/2, 1, W - bw - 1), y - bh - 1, bw, bh); card.style.setProperty('--f', bw/(small ? 24.5 : 46) + 'em');
  screen.classList.toggle('carded', !!up);
  shut.setAttribute('aria-expanded', open); shut.tabIndex = open ? -1 : 0;
  for (const el of [center, barEl, left, right, card]) el.inert = !(open && (el === center ? kind !== 'bar' : el === barEl ? kind === 'bar' : el === card ? up : screen.classList.contains('pair')));
  document.querySelectorAll('#where button').forEach(b => b.setAttribute('aria-pressed', b.dataset.mode === mode));
  document.querySelectorAll('#edges button').forEach(b => b.setAttribute('aria-pressed', !thin.checked && b.dataset.edge === side));
}
const setOpen = v => { clearTimeout(timer); clearTimeout(leave); if (open === v && !says) return; open = v; says = null; if (!v) tool = null, mark(barEl, null); put(); };
const edge = e => { places[mode] = { edge: e, at: .5 }; };

function measure() {
  const w = desk.clientWidth; small = w < 620 || innerWidth < innerHeight*1.08; W = !small ? 104 : w < 620 ? 40 : 58; H = small ? 60 : 54;
  // as big as the page allows, and never taller than the window
  em = small ? w/(W*1.03 + 4) : Math.min(w/112, innerHeight*.82/(H + 7)); laptop.style.fontSize = em + 'px'; screen.style.width = W + 'em'; screen.style.height = H + 'em';
  screen.classList.toggle('small', small); screen.classList.add('still'); screen.dataset.kind = ''; put(); void screen.offsetWidth; screen.classList.remove('still');
}

// ---- dragging: it stands up near a side, lies down near the top and the bottom ----
const spot = e => { const r = screen.getBoundingClientRect(); return [(e.clientX - r.left)/em, (e.clientY - r.top)/em]; };
isle.addEventListener('pointerdown', e => {
  if ((open || says) && e.target.closest('button,input,.list,.line')) return;
  if (e.button) return;
  drag = null; isle.setPointerCapture(e.pointerId); isle.dataset.from = `${e.clientX},${e.clientY}`;
});
isle.addEventListener('pointermove', e => {
  if (!isle.hasPointerCapture(e.pointerId) || !isle.dataset.from) return;
  const [fx, fy] = isle.dataset.from.split(',').map(Number);
  if (!drag) { if (Math.hypot(e.clientX - fx, e.clientY - fy) < 6) return; stop(); clearTimeout(timer); open = false; says = null; tool = null; thin.checked = false; drag = {}; put(); }
  const [x, y] = spot(e), up = x < 8 || x > W - 8, w = up ? 4.4 : 20.8, h = up ? 13.6 : 3.2;
  screen.dataset.kind = up ? 'up' : 'flat';
  set(isle, clamp(x - w/2, 0, W - w), clamp(y - h/2, 0, H - 4.6 - h), w, h); isle.style.borderRadius = Math.min(w, h)/2 + 'em';
});
const drop = e => {
  if (!isle.dataset.from) return; delete isle.dataset.from;
  if (!drag) { if (e.type === 'pointerup' && !open) setOpen(true); return; }
  const [x, y] = spot(e), base = H - 4.6, d = { top: y, bottom: base - y, left: x, right: W - x };
  const to = Object.keys(d).sort((a, b) => d[a] - d[b])[0], side = to === 'left' || to === 'right';
  let at = clamp(side ? y/base : x/W, 0, 1); if (Math.abs(at - .5) < .09) at = .5;
  places[mode] = { edge: to, at }; drag = null; put(); quiet = performance.now();
};
isle.addEventListener('pointerup', drop); isle.addEventListener('pointercancel', drop);
let quiet = 0;
shut.addEventListener('click', e => { if (e.detail === 0) setOpen(true), setTimeout(() => $('button', isle.querySelector('.plate'))?.focus({ preventScroll: true }), 60); });   // from the keyboard
// resting the mouse on it opens it; leaving closes it
isle.addEventListener('pointerenter', e => { clearTimeout(leave); if (e.pointerType === 'mouse' && !open && !says && performance.now() - quiet > 800) timer = setTimeout(() => { if (!drag) setOpen(true); }, 900); });
isle.addEventListener('pointerleave', () => clearTimeout(timer));
screen.addEventListener('pointerdown', e => { if (!e.target.closest('.isle,.plate') && (open || says)) { stop(); setOpen(false); } });
desk.addEventListener('keydown', e => { if (e.key === 'Escape' && open) { setOpen(false); shut.focus({ preventScroll: true }); } });

document.getElementById('where').addEventListener('click', e => { const b = e.target.closest('button'); if (!b) return; const was = open; stop(); setOpen(false); mode = b.dataset.mode; put(); if (was) setTimeout(() => setOpen(true), 620); });
document.getElementById('edges').addEventListener('click', e => { const b = e.target.closest('button'); if (!b) return; stop(); thin.checked = false; setOpen(false); edge(b.dataset.edge); put(); setTimeout(() => setOpen(true), 480); });
thin.addEventListener('change', () => { stop(); setOpen(false); if (thin.checked) edge('top'); put(); });

// ---- the strongest things it does, each one played on the laptop ----
let run = 0;
function stop() { run++; }
const wait = ms => new Promise(r => setTimeout(r, ms));
const shows = document.getElementById('shows'), said = document.getElementById('said');
const tell = html => { news.innerHTML = html; };
const SHOW = {
  async song(on) { wide.st.playing = true; await begin('media', on); },
  async goal(on) {
    await shut_(on); if (!on()) return;
    tell(`<div class="scored"><div class="win-by">${crest('BAR')}<span><small>Barcelona</small></span><strong>2 - 1</strong><span><small>Real Madrid</small></span>${crest('RMA')}</div><div class="goal" aria-hidden="true">GOOOAL!</div></div>`);
    says = 'goal'; put(); await wait(5200); if (on()) { says = null; put(); }
  },
  async lines(on) { await begin('matches', on); if (on()) { wide.st.goal = 1; wide.view('pitch'); } },
  async note(on) {
    await shut_(on); if (!on()) return;
    tell(`<div class="msg"><span class="app"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7.9 20A9 9 0 1 0 4 16.1L2 22Z" fill="#fff"/></svg></span><p><b>Sara</b>See you at seven</p><button data-open>Open</button></div>`);
    says = 'note'; put(); await wait(7000); if (on()) { says = null; put(); }
  },
  async game(on) { await shut_(on); if (on()) { says = 'game'; put(); } },
  async boost(on) { wide.st.mem = 61; await begin('system', on); await wait(900); if (on()) $('.boost', center)?.click(); },
  async phone(on) { await begin('phone', on); },
};
async function shut_(on) { const was = open || says; setOpen(false); if (was) await wait(480); if (on()) { thin.checked = false; if (mode !== 'desk' || places.desk.edge !== 'top') { mode = 'desk'; edge('top'); put(); await wait(420); } } }
async function begin(tab, on) {
  if (says || !open || mode !== 'desk' || places.desk.edge !== 'top') { await shut_(on); if (!on()) return; }
  wide.pick(tab); if (tab === 'media') mark(right, tab);
  if (!open) { setOpen(true); await wait(650); }
}
shows.addEventListener('click', e => {
  const b = e.target.closest('button'); if (!b) return; const me = ++run;
  shows.querySelectorAll('button').forEach(x => x.setAttribute('aria-pressed', x === b));
  said.querySelectorAll('p').forEach(p => { p.hidden = p.dataset.for !== b.dataset.show; });
  if (shows.scrollWidth > shows.clientWidth) b.scrollIntoView({ inline: 'center', block: 'nearest' });
  // the buttons go to the top, so that the laptop under them is in view
  scrollBy({ top: shows.getBoundingClientRect().top - 14, behavior: calm ? 'auto' : 'smooth' });
  SHOW[b.dataset.show](() => run === me);
});
news.addEventListener('click', e => { if (e.target.closest('[data-open]')) { stop(); says = null; wide.pick('alerts'); open = true; put(); } });
document.getElementById('walls').addEventListener('click', e => { const b = e.target.closest('button'); if (!b) return; desk.dataset.wall = b.dataset.wall; b.parentNode.querySelectorAll('button').forEach(x => x.setAttribute('aria-pressed', x === b)); if (says === 'game') setOpen(false); });

addEventListener('resize', measure);
new ResizeObserver(measure).observe(desk);
measure();
// the first time it is seen, it opens by itself
new IntersectionObserver((es, o) => { if (es[0].isIntersecting) { o.disconnect(); laptop.classList.add('up'); setTimeout(() => { laptop.classList.add('flat'); if (!run) setOpen(true); }, calm ? 0 : 1250); } }, { threshold: .5 }).observe(desk);
