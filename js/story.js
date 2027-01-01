// Turns the scroll position into the shape of the ink, and keeps the real
// notch screens (plain HTML) lying exactly on it.
import { createInk, CAM } from './ink.js';
import { showTab, tabNow, play } from './notch.js';

const $ = (q, el = document) => el.querySelector(q);
const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
const mix = (a, b, t) => a + (b - a)*t;
const ease = (a, b, v) => { const t = clamp((v - a)/(b - a)); return t*t*(3 - 2*t); };
const calm = matchMedia('(prefers-reduced-motion: reduce)');

const canvas = $('#ink'), stage = $('#stage'), center = $('#center'), left = $('#left'), right = $('#right'), shut = $('#shut'), foldBtn = $('#fold');
const dark = $('#dark'), end = $('#end');
const DROP = 0, NOTE = 1, BALL = 2, MOON = 3, PHONE = 4, PANEL = 5;

const MINT = { a: [.215, .93, .56], b: [.075, .62, .335] };      // linear light
const DUSK = { a: [.035, .035, .16], b: [.62, .20, .16] };

const ink = createInk(canvas);
const plain = () => document.documentElement.classList.add('no-ink');
if (!ink) plain();
canvas.addEventListener('webglcontextlost', e => { e.preventDefault(); plain(); });
canvas.addEventListener('webglcontextrestored', () => location.reload());

let W = 1, H = 1, asp = 1, tall = false, stops = [], marks = [], scale = 1;

// ---- one state of the ink for each stop -------------------------------------------------
const eyes = (x1, y1, x2, y2, z, r) => [[x1, y1, z, r], [x2, y2, z, r]];
function layout() {
  const side = document.documentElement.dir === 'rtl' ? -1 : 1;
  const X = tall ? 0 : side*(asp - Math.min(.56*asp, 1.08) - .09*asp);
  const hw = tall ? asp*.93 : Math.min(.56*asp, 1.08);
  const hh = tall ? Math.min(hw*.92, .46) : hw/1.9;
  const os = tall ? Math.min(.62, asp*1.2) : .98, oy = tall ? .24 : -.1;
  const thing = (shape, e, o = {}) => ({ shape, c: [X, oy], s: os, p: [hw, hh], neck: [.045*os, 0, .2*os], ny: oy + .40*os, eyes: e, trio: 0, drip: 1, night: 0, sag: .17, ...o });
  const py = tall ? 1 - .36 - hh : -.1;
  const open = (o = {}) => ({ shape: PANEL, c: [X, py], s: 1, p: [hw, hh], neck: [.10, hw*.36, .16], ny: py + hh - .05,
    eyes: [[X - .1, py + hh + (tall ? .13 : .17), .17, tall ? .05 : .066], [X + .1, py + hh + (tall ? .13 : .17), .17, tall ? .05 : .066]], world: true, trio: 0, drip: 1, night: 0, sag: .16, ...o });
  // Matches is taller than the other tabs, as in the app: a big match, and small ones under it
  const mh = tall ? hh*1.1 : Math.min(hw/1.42, .7), mc = tall ? 1 - .36 - mh : -.05;
  const tallTab = { drip: tall ? 0 : 1, c: [X, mc], p: [hw, mh], ny: mc + mh - .05, eyes: [-.1, .1].map(x => [X + x, mc + mh + (tall ? .13 : .17), .17, tall ? .05 : .066]) };
  const hs = tall ? Math.min(.66, asp*1.3) : 1, hy = tall ? .30 : .0;
  const hero = { shape: DROP, c: [0, hy], s: hs, p: [hw, hh], neck: [.17*hs, 0, .36*hs], ny: hy + .36*hs, eyes: eyes(-.165, .03, .165, .03, .33, .148), trio: 0, drip: 1, night: 0, sag: .17 };
  const T = Math.min(.95*asp, 2.1), tw = tall ? hw : .431*T, th = tall ? .58 : tw/1.78, ty = tall ? 1 - .22 - th : 1 - .30 - th;
  const trio = open({ c: [0, ty], p: [tw, th], ny: ty + th - .05, neck: [.07, tw*.5, .1], trio: tall ? 0 : 1, sag: .1, drip: 0,
    eyes: [[-.085, ty + th + .11, .16, .05], [.085, ty + th + .11, .16, .05]] });
  trio.side = [.74*T, .26*T, th, ty]; trio.full = [tw, th];
  const fall = { ...hero, c: [0, -.30], s: hs*.42, neck: [.012, 0, .10], ny: -.22 };
  const night = { night: 1 };
  stops = [hero,
    thing(NOTE, eyes(-.335, -.34, .225, -.28, .085, .085)), open(),
    thing(BALL, eyes(-.17, .05, .17, .05, .385, .115)), open(tallTab),
    thing(MOON, eyes(-.345, -.02, -.235, -.235, .10, .073), night), open(night),
    thing(PHONE, eyes(-.12, .315, .12, .315, .055, .088)), open(),
    trio, fall,
    { ...hero }];
  const plate = (el, hw, hh, demo) => {
    const w = (hw - .043)*H, h = (hh - .043)*H;
    el.style.width = w + 'px'; el.style.height = h + 'px';
    el.style.borderRadius = .097*H/2 + 'px';
    el.style.fontSize = (el !== center ? w/27 : !tall ? w/46 : Math.min(w/23.5, h/(demo ? 32.5 : 21))) + 'px';
  };
  layout.high = h => { const v = (h - .043)*H + 'px'; if (center.style.height !== v) center.style.height = v; };
  const size = k => { const s = stops[k]; plate(center, ...s.p, k === 9); };
  layout.size = size; layout.key = -1;
  plate(left, trio.side[1], trio.side[2]); plate(right, trio.side[1], trio.side[2]);
  document.documentElement.classList.toggle('tall', tall);
}

function measure() {
  W = canvas.clientWidth || innerWidth; H = canvas.clientHeight || innerHeight; asp = W/H; tall = asp < 1.08;
  layout();
  const y = scrollY, vh = innerHeight, top = el => el.getBoundingClientRect().top + y;
  marks = [0];
  for (const s of document.querySelectorAll('.feature')) {
    const a = top(s), room = s.offsetHeight - vh;
    marks.push(a + room*.10, a + room*.82);
  }
  const d = $('#try'), a = top(d), room = d.offsetHeight - vh;
  marks.push(a + room*.12);
  marks.push(top(dark) - vh*.62);
  marks.push(top(end) - vh*.55);
  if (ink) ink.resize(W, H, quality());
}
const quality = () => Math.min(devicePixelRatio || 1, 2, Math.sqrt(2.4e6/(W*H)))*scale;
function indexAt(y) {
  const n = marks.length - 1;
  for (let i = 0; i < n; i++) if (y < marks[i + 1]) return i + clamp((y - marks[i])/(marks[i + 1] - marks[i]));
  return n;
}
export const goTo = k => scrollTo({ top: marks[k] + 1, behavior: calm.matches ? 'auto' : 'smooth' });

// ---- pointer ----------------------------------------------------------------------------
const mouse = { x: .25, y: -.1, sx: 0, sy: 0, at: -1e9 };
addEventListener('pointermove', e => {
  mouse.x = (e.clientX/W*2 - 1)*asp; mouse.y = 1 - e.clientY/H*2; mouse.at = performance.now();
}, { passive: true });
addEventListener('pointerdown', e => {
  if (e.target.closest('a,button,input,select,#stage .plate')) return;
  const x = (e.clientX/W*2 - 1)*asp, y = 1 - e.clientY/H*2;
  if (Math.hypot(x - pos.x, y - pos.y) < .5 && near !== PANEL) { pos.vy += 2.6; pos.vx += (pos.x - x)*6; poke = 1; blinkAt = 0; }
});

// ---- the open notch you can press: it gets taller for Matches, and closes the way the app does,
// first the two sides go back behind it, then the notch itself closes ----
let folded = false, fold = 0, grow = 1, lift = 0;
const setFold = v => { folded = v; active = performance.now(); foldBtn.setAttribute('aria-pressed', v); foldBtn.classList.toggle('is', v); };
foldBtn.addEventListener('click', () => setFold(!folded));
shut.addEventListener('click', () => { setFold(false); foldBtn.focus({ preventScroll: true }); });
function living(dt, still) {
  const N = stops[9], [tw, th] = N.full, want = tabNow() === 'matches' && !tall && shown === 9 ? 1.3 : 1;
  const go = (v, to, per) => still ? to : to > v ? Math.min(to, v + per) : Math.max(to, v - per);
  fold = go(fold, folded ? 1 : 0, dt/(folded ? .62 : .85));
  grow += (want - grow)*(still ? 1 : 1 - Math.exp(-dt*9));
  if (fold > 0 && fold < 1 || Math.abs(want - grow) > .003) active = performance.now();
  const q = ease(tall ? 0 : .38, 1, fold), h = mix(th*grow, .1, q), top = N.side[3] + th;
  N.p = [mix(tw, .25, q), h]; lift = top - h - N.c[1]; N.c = [0, top - h]; N.shutting = q; N.trio = tall ? 0 : 1 - ease(0, .5, fold);
  N.neck[1] = mix(tw*.5, .1, q);
  if (shown === 9) { layout.high(h); const x = (tw - N.p[0])*H/2; center.style.clipPath = x > .5 ? `inset(0 ${x}px round ${.097*H/2}px)` : ''; }
  else center.style.clipPath = '';
}

// ---- the loop ---------------------------------------------------------------------------
const pos = { x: 0, y: .3, vx: 0, vy: 0 };
let s = 0, last = 0, time = 0, poke = 0, blinkAt = 2500, near = 0, slow = 0, seen = 0, shown = -1, active = 0;
const look1 = [0, 0, 1], look2 = [0, 0, 1];
const sections = [...document.querySelectorAll('[data-from]')].map(el => ({ el, a: +el.dataset.from, b: +el.dataset.to }));

function frame(now) {
  requestAnimationFrame(frame);
  const idle = now - Math.max(mouse.at, active) > 5000;
  if (now - last < (idle ? 30 : 9.5)) return;            // no need for 240 pictures a second
  if (ink?.failed) plain();
  if (!ink || ink.failed || !ink.ready()) return;
  canvas.classList.add('on');
  const gap = now - last, dt = Math.min(gap/1000, .05); last = now;
  const still = calm.matches;
  if (!still) time += dt;

  const goal = indexAt(scrollY), before = s;
  s = still || Math.abs(goal - s) > 3 ? goal : s + (goal - s)*(1 - Math.exp(-dt*7.5));
  if (Math.abs(goal - s) > .002) active = now;
  living(dt, still);
  const i = Math.min(Math.floor(s), stops.length - 2), m0 = ease(.24, .76, s - i), A = stops[i], B = stops[i + 1];
  // the sides come out after the notch has opened, and go back before it closes
  const leaves = A.side && !tall, comes = B.side && !tall, m = leaves ? ease(.38, 1, m0) : comes ? ease(0, .66, m0) : m0;
  const k = m < .5 ? i : i + 1, N = stops[k], L = (a, b) => mix(a, b, m);
  near = N.shape;
  if (k === 9) pos.y += lift;                            // its top edge stays where it is

  for (const t of sections) {
    const o = ease(t.a - .62, t.a - .30, s)*(1 - ease(t.b + .30, t.b + .62, s));
    t.el.style.opacity = o; t.el.style.visibility = o < .01 ? 'hidden' : '';
  }

  const dr = dark.getBoundingClientRect();
  const hidden = dr.top <= -220 && dr.bottom >= innerHeight;
  canvas.style.visibility = hidden ? 'hidden' : '';
  stage.style.display = hidden ? 'none' : '';
  if (hidden) return;

  const ceil = s > 10.2 ? 1 - 2*dr.bottom/H : 1;
  const pool = s > 10.2 ? -2 : 1 - 2*dr.top/H;

  // the body follows its place like something heavy and wet
  const flat = (A.shape === PANEL ? 1 - m : 0) + (B.shape === PANEL ? m : 0);
  const hover = (1 - flat)*(now - mouse.at < 4000 ? 1 : 0);
  const pull = clamp(1 - Math.hypot(mouse.x - pos.x, mouse.y - pos.y)/1.1)*hover;
  const bob = (i < 2 && A.shape !== DROP || B.shape === NOTE) ? Math.sin(time*5.2)*.012*(1 - flat) : Math.sin(time*1.3)*.008*(1 - flat);
  const tx = L(A.c[0], B.c[0]) + (mouse.x - pos.x)*.10*pull, ty = L(A.c[1], B.c[1]) + (ceil - 1) + (mouse.y - pos.y)*.07*pull + (still ? 0 : bob);
  if (still || ceil !== 1) { pos.x = tx; pos.y = ty; pos.vx = pos.vy = 0; }
  else for (let n = 0; n < 2; n++) {
    const h = dt/2;
    pos.vx += ((tx - pos.x)*150 - pos.vx*13)*h; pos.vy += ((ty - pos.y)*150 - pos.vy*13)*h;
    pos.x += pos.vx*h; pos.y += pos.vy*h;
  }
  const dx = pos.x - L(A.c[0], B.c[0]), dy = pos.y - L(A.c[1], B.c[1]);
  const str = clamp(1 + Math.abs(pos.vy)*.05*(1 - flat), 1, 1.18);
  poke *= Math.exp(-dt*2.5);

  mouse.sx += (clamp(mouse.x/asp, -1, 1) - mouse.sx)*(1 - Math.exp(-dt*4));
  mouse.sy += (clamp(mouse.y, -1, 1) - mouse.sy)*(1 - Math.exp(-dt*4));
  const trio = leaves ? A.trio*(1 - ease(0, .55, m0)) : comes ? B.trio*ease(.5, 1, m0) : 0, loose = 1 - ease(0, .6, trio);
  const turn = L(A.shape === PANEL ? .09 : A.shape === DROP ? .14 : .30, B.shape === PANEL ? .09 : B.shape === DROP ? .14 : .30);
  const sway = still ? 0 : Math.sin(time*.7)*.10*(1 - flat);
  const rot = [(-mouse.sx*turn + sway)*loose*(tall ? .5 : 1), (mouse.sy*turn*.45)*loose];
  const cam = [mouse.sx*.16, mouse.sy*.10, CAM];

  // eyes
  const asleep = s > 10.5 ? ease(10.6, 11, s) : 0;
  if (now > blinkAt + 190) blinkAt = now + 1800 + Math.random()*3600;
  const blink = still ? 0 : Math.max(0, 1 - Math.abs(now - blinkAt - 90)/90);
  const lid = Math.max(blink, 4*m*(1 - m)*.9, asleep*.86, poke*.3);
  const S = L(A.s, B.s);
  const place = (T, n) => {
    const e = T.eyes[n];
    if (T.world) return [e[0] + dx, e[1] + dy, e[2], e[3]];
    const [a, b] = rot, lx = e[0], ly = e[1], lz = e[2];
    const y = Math.cos(b)*ly - Math.sin(b)*lz, z1 = Math.sin(b)*ly + Math.cos(b)*lz;
    const x = Math.cos(a)*lx - Math.sin(a)*z1, z = Math.sin(a)*lx + Math.cos(a)*z1;
    return [pos.x + x*T.s, pos.y + y*T.s*(str), z*T.s, e[3]*T.s];
  };
  const eye = n => { const a = place(A, n), b = place(B, n); return a.map((v, j) => L(v, b[j])); };
  const e1 = eye(0), e2 = eye(1);
  const idleLook = now - mouse.at > 6000;
  const gx = idleLook ? pos.x + Math.sin(time*.6)*1.2 : mouse.x, gy = idleLook ? pos.y - .3 + Math.sin(time*.43)*.4 : mouse.y;
  for (const [e, l] of [[e1, look1], [e2, look2]]) {
    let v = [gx - e[0], gy - e[1], 1.15]; const n = Math.hypot(...v); v = v.map(q => q/n);
    const g = still ? 1 : 1 - Math.exp(-dt*11);
    for (let q = 0; q < 3; q++) l[q] += (v[q] - l[q])*g;
    const r = Math.hypot(...l); for (let q = 0; q < 3; q++) l[q] /= r;
  }

  const night = L(A.night, B.night), wall = k => MINT[k].map((v, j) => mix(v, DUSK[k][j], night));
  const P = A.shape === PANEL && B.shape === PANEL ? [L(A.p[0], B.p[0]), L(A.p[1], B.p[1])] : A.shape === PANEL ? A.p : B.p;
  const sd = stops[9].side;
  const only = (shape, lim = .5) => (A.shape === shape ? 1 - ease(0, lim, m) : 0) + (B.shape === shape ? ease(1 - lim, 1, m) : 0);

  if (ink) {
    ink.draw({
      uTime: time, uCam: cam, uC: [pos.x, pos.y], uS: S, uRot: rot, uStretch: [str, 1/str], uA: A.shape, uB: B.shape, uM: m, uPanel: P,
      uNeck: [L(A.neck[0], B.neck[0]), L(A.neck[1], B.neck[1]), L(A.neck[2], B.neck[2])], uNeckY: L(A.ny, B.ny) + dy,
      uTop: [ceil, tall ? asp*1.05 : Math.min(asp*.82, 1.5), L(A.sag, B.sag)],
      uTrio: [trio, sd[0]*ease(.15, 1, trio), sd[1], sd[2]], uTrioY: sd[3] + pos.y - L(A.c[1], B.c[1]),
      uPool: pool, uDrip: [pos.x - (tall ? asp*.80 : mix(Math.min(.66, asp*.37), P[0]*.36 + .40, flat)), pos.x + (tall ? asp*.84 : mix(Math.min(.56, asp*.315), P[0]*.36 + .33, flat)), L(A.drip, B.drip)],
      uWob: still ? 0 : clamp(Math.abs(s - before)*9 + poke, 0, 1)*(1 - .8*flat), uSpin: time*.25 + s*3.5,
      uE1: e1, uE2: e2, uL1: look1, uL2: look2, uLid: lid,
      uWallA: wall('a'), uWallB: wall('b'), uShort: tall ? 1 : 0, uInk: [.00018, .0012, .0008], uCut: ease(.7, 1, flat), uSeep: flat*(1 - trio)*(tall ? .55*L(A.drip, B.drip) : 1),
      uBall: only(BALL), uFace: only(PHONE), uStars: night, uOut: 0,
    });
    // too slow on this computer: draw fewer dots
    if (!idle && gap < 200 && ++seen > 30) {
      slow = slow*.92 + gap*.08;
      if (slow > 21 && scale > .4 && !window.__still) { scale *= .82; seen = 0; slow = 0; ink.resize(W, H, quality()); }
    }
  }

  // the real screens, laid on the ink
  const on = N.shape === PANEL ? ease(.86, 1, k === i ? 1 - m : m) : 0;
  if (N.shape === PANEL && shown !== k) { shown = k; layout.size(k); showTab(k); }
  if (!on && shown !== k) { shown = -1; if (folded) setFold(false); }
  const half = H/2, persp = `${CAM*half}px`;
  if (stage.style.perspective !== persp) stage.style.perspective = persp;
  stage.style.perspectiveOrigin = `${W/2 + cam[0]*half}px ${H/2 - cam[1]*half}px`;
  const lay = (el, x, y, o, a = 0, b = 0) => {
    el.style.opacity = o; el.style.visibility = o < .02 ? 'hidden' : 'visible';
    if (o >= .02) el.style.transform = `translate(-50%,-50%) translate3d(${W/2 + x*half}px,${H/2 - y*half}px,0) rotateY(${-a}rad) rotateX(${-b}rad) translateZ(${.053*half}px) scale(${.97 + .03*o})`;
  };
  const q = k === 9 ? N.shutting : 0;
  lay(center, pos.x, pos.y, on*(1 - ease(.05, .45, q)), ...rot);
  lay(shut, pos.x, pos.y, on*ease(.8, 1, q), ...rot);
  const so = tall ? 0 : ease(.72, .97, trio);
  for (const [el, d] of [[left, -1], [right, 1]]) lay(el, pos.x + d*sd[0]*ease(.15, 1, trio), sd[3] + dy, so);
  play(on > .5 ? k : -1);
}

addEventListener('resize', measure);
addEventListener('scroll', () => { active = performance.now(); }, { passive: true });
document.addEventListener('langchange', () => { measure(); shown = -1; });
document.fonts?.ready.then(measure);
measure();
s = indexAt(scrollY); pos.x = stops[Math.round(s)].c[0]; pos.y = stops[Math.round(s)].c[1];
requestAnimationFrame(frame);
new ResizeObserver(measure).observe(document.body);
