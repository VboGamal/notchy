// Language, the closed looks and the themes.
import { AR } from './ar.js';
import './story.js';
import './desk.js';

const $$ = q => [...document.querySelectorAll(q)];
const root = document.documentElement;

// ---- language: English is in the page, Arabic in ar.js ----
const texts = $$('[data-t]').map(el => ({ el, en: el.innerHTML, ar: AR[el.dataset.t] }));
const button = document.getElementById('lang');
function speak(ar, keep) {
  root.lang = ar ? 'ar' : 'en'; root.dir = ar ? 'rtl' : 'ltr';
  for (const t of texts) t.el.innerHTML = ar ? t.ar ?? t.en : t.en;
  button.textContent = ar ? 'English' : 'العربية'; button.lang = ar ? 'en' : 'ar';
  document.title = ar ? AR.title : 'Notchy, a notch for Windows';
  if (keep) try { localStorage.setItem('notchy-lang', root.lang); } catch {}
  document.dispatchEvent(new Event('langchange'));
}
button.addEventListener('click', () => speak(root.lang !== 'ar', true));
let saved = null; try { saved = localStorage.getItem('notchy-lang'); } catch {}
if (saved ? saved === 'ar' : location.hash === '#ar') speak(true);

// ---- the nine closed looks ----
const big = document.getElementById('look'), song = document.getElementById('song');
let look = 'eyes';
const drawLook = () => {
  big.src = `img/look-${look}${song.checked ? '-song' : ''}.webp`;
  $$('#looks button').forEach(b => b.setAttribute('aria-pressed', b.dataset.look === look));
};
document.getElementById('looks').addEventListener('click', e => { const b = e.target.closest('button'); if (b) { look = b.dataset.look; drawLook(); } });
song.addEventListener('change', drawLook);

// ---- the six themes ----
const show = document.getElementById('theme');
document.getElementById('themes').addEventListener('click', e => {
  const b = e.target.closest('button'); if (!b) return;
  show.src = `img/theme-${b.dataset.theme}.webp`; show.style.animation = 'none'; void show.offsetWidth; show.style.animation = '';
  document.getElementById('themebox').dataset.theme = b.dataset.theme;
  $$('#themes button').forEach(x => x.setAttribute('aria-pressed', x === b));
});
