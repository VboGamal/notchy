// my version (Notchy): Settings as nine tabs along the top. The rows are moved, not rebuilt, so their
// listeners stay. The pages keep their ids (prefs.js, the search and the app go by them): island is
// the Notch tab, themes-page is Appearance, connections is Updates. What no tab takes stays in #old.
(() => {
  const $ = (s, r = document) => r.querySelector(s);
  // the row a control is in
  const row = (s) => $(s)?.closest('.row');
  const f = (k) => row(`[data-feature="${k}"]`);

  const old = document.createElement('div');
  old.id = 'old';
  old.hidden = true;
  document.body.append(old);

  const group = (name, note, rows) => {
    const g = document.createElement('div');
    g.className = 'group';
    const h = document.createElement('h2');
    h.textContent = name;
    if (note) {
      const s = document.createElement('small');
      s.textContent = note;
      h.append(s);
    }
    const card = document.createElement('div');
    card.className = 'card';
    card.append(...rows.filter(Boolean));
    g.append(h, card);
    return g;
  };

  // everything is found before anything moves
  const cal = $('#cal-url').closest('.group');
  const loc = $('#loc-now').closest('.group');
  const calRows = [...cal.querySelector('.card').children, cal.querySelector('.how')];
  const locRows = [...loc.querySelector('.card').children];
  const hint = $('.side-foot');
  const pages = [
    ['general', [
      group('Basics', '', [row('[data-lang]'), row('[data-general=shown]'), $('#startup-row'), $('#startup-store-row'), row('[data-clock]')]),
      group('Location', 'For prayer times and the weather', locRows),
    ]],
    ['island', [
      group('Place', '', [row('[data-orient]'), f('lineAlways'), row('[data-browser]'), f('barClear'), row('[data-general-action=resetPosition]')]),
      group('Focus timer', '', [row('#focus-min'), row('#break-min'), row('#long-break-min')]),
      group('Shows while closed', '', [f('mediaPill'), f('trackPeek'), f('slidePrayer'), f('slideStats'), f('aiStatus')]),
      group('Games and full screen', '', [f('hideFullscreen'), f('gameStats')]),
    ]],
    ['alerts', [
      group('When something changes', '', ['hudVolume', 'hudBrightness', 'battery', 'kbdToast', 'capsToast', 'slowNetToast', 'screenshotToast'].map(f)),
      group('Apps and calendar', '', [f('appNotify'), f('notifyCount'), f('notifyTab'), ...calRows]),
      group('Privacy', '', [f('privacyDots'), f('clipboardHistory')]),
    ]],
    ['connections', [
      group('Version', '', [$('#update-check-row'), $('#update-row'), $('#credit-row')]),
      group('Start over', '', [row('#reset-all')]),
    ]],
  ];
  const looks = group('Closed notch', 'What you see most of the day', [row('#closed-look'), row('#closed-song'), f('closedTheme')]);
  const opened = group('Open notch', '', [row('#open-look'), row('#accent')]);
  const size = group('Size on the desktop', '', [row('#closed-size'), row('#open-size')]);
  const there = group('Size over a browser', '', [row('#browser-size'), row('#browser-open-size')]);
  const themes = $('#themes').closest('.group');
  const h = document.createElement('h2');
  h.textContent = 'Theme';
  const note = document.createElement('small');
  note.textContent = 'The colour when it is open';
  h.append(note);
  themes.prepend(h);

  for (const [id, groups] of pages) {
    const page = document.getElementById(id);
    old.append(...page.querySelectorAll(':scope > .group'));
    page.append(...groups);
  }
  const appearance = $('#themes-page');
  appearance.insertBefore(size, themes);
  appearance.insertBefore(there, themes);
  appearance.insertBefore(opened, size);
  appearance.insertBefore(looks, opened);
  if (hint) $('#general .group').append(hint);

  // the tabs: the sidebar's own links, in order, along the top
  const ICONS = {
    island: '<svg viewBox="0 0 24 24"><path d="M2 5h20M5 5v5a4 4 0 0 0 4 4h6a4 4 0 0 0 4-4V5"/></svg>',
    connections: '<svg viewBox="0 0 24 24"><path d="M20 11a8 8 0 0 0-14.3-4L3 9.5M3 4v5.5h5.5M4 13a8 8 0 0 0 14.3 4l2.7-2.5M21 20v-5.5h-5.5"/></svg>',
  };
  const NAMES = { general: 'General', 'themes-page': 'Appearance', island: 'Notch', widgets: 'Widgets', faith: 'Prayer & Dhikr', matches: 'Matches', alerts: 'Alerts & Privacy', connections: 'Updates', help: 'Support' };
  const side = $('.side');
  for (const [id, name] of Object.entries(NAMES)) {
    const a = $(`.side a[data-page="${id}"]`);
    const svg = document.createElement('template');
    svg.innerHTML = ICONS[id] || a.querySelector('svg').outerHTML;
    const span = document.createElement('span');
    span.textContent = name;
    a.replaceChildren(svg.content, span);
    side.append(a);
    const title = $(`#${id} > h1`);
    if (title) title.textContent = name;
  }
  $('.titlebar').insertBefore($('.search'), $('.win-btns'));
  document.body.classList.add('tabbed');

  console.assert(!document.querySelector('.page [data-feature=hudVolume]')?.closest('#old') && $('#alerts [data-feature=hudVolume]') && $('#connections #reset-all'), 'tabs: rows moved');
})();
