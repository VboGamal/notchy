// Notchy: Settings › Support. The ways to give (copied, never opened: the person pays in their own
// app), and what they write, which goes to a form once they press Send (notchy-native feedback.rs).
(() => {
  const $ = (s) => document.querySelector(s);
  for (const b of document.querySelectorAll('#help [data-copy]')) {
    b.addEventListener('click', async () => {
      try { await navigator.clipboard.writeText(b.dataset.copy); } catch { return; }
      b.textContent = 'Copied';
      setTimeout(() => { b.textContent = 'Copy'; }, 1600);
    });
  }

  const text = $('#fb-text');
  const send = $('#fb-send');
  const said = $('#fb-said');
  const kinds = [...document.querySelectorAll('[data-fb]')];
  const say = (t, tone = '') => { said.textContent = t; said.dataset.tone = tone; };
  const ready = () => { send.disabled = !text.value.trim(); };
  for (const b of kinds) b.addEventListener('click', () => kinds.forEach((k) => k.setAttribute('aria-checked', String(k === b))));
  text.addEventListener('input', () => { ready(); say(''); });
  send.addEventListener('click', async () => {
    send.disabled = true;
    say('Sending…');
    const kind = kinds.find((k) => k.getAttribute('aria-checked') === 'true').dataset.fb;
    const ok = await window.prefs.feedback({ kind, text: text.value, reply: $('#fb-reply').value, about: $('#fb-about').checked }).catch(() => false);
    // what they wrote stays when it did not go
    if (ok) text.value = '';
    say(ok ? 'Sent. Thank you!' : "Couldn't send. Check your internet connection and try again", ok ? 'ok' : 'bad');
    ready();
  });
  ready();
})();