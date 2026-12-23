// my version: synced lyrics (LRCLIB, through the app: lyrics-get) for the song playing, as a line
// in the closed notch (it grows wider) and two lines in the Media tab.
(() => {
  // "[mm:ss.xx] text" lines, in order; lines without a time or text are dropped
  const parse = (lrc) => (lrc || '').split('\n').map((l) => {
    const m = l.match(/^\[(\d+):(\d+(?:\.\d+)?)\](.*)$/);
    return m ? { t: +m[1] * 60 + +m[2], text: m[3].trim() } : null;
  }).filter((x) => x && x.text);
  console.assert(parse('[00:01.50] hi\n[01:02] yo\n[01:05]\nnope')[1].t === 62 && parse('[00:01.50] hi')[0].t === 1.5, 'lyrics: parse');

  const pill = document.createElement('span');
  pill.id = 'c-lyric';
  pill.dir = 'auto';
  $('.l-compact .c-title').append(pill);
  const box = document.createElement('div');
  box.className = 'm-lyrics';
  box.innerHTML = '<div class="now" dir="auto"></div><div class="next" dir="auto"></div>';
  $('#v-media .m-body').append(box);

  let key = '';
  let lines = [];
  let shown = null;

  // a video's "Artist - Title (Official Audio) [4K] ft. X" to the song's artist and title
  const clean = (s) => (s || '').replace(/\s*[([][^)\]]*[)\]]/g, '').replace(/\s+(ft|feat)\.?\s.*$/i, '').replace(/\s*-\s*Topic$|VEVO$/i, '').trim();
  function song(m) {
    let title = clean(m.title);
    let artist = clean(m.artist);
    if (title.includes(' - ') && (!artist || title.startsWith(artist))) [artist, title] = title.split(' - ', 2).map((x) => x.trim());
    return { title, artist };
  }
  const s0 = song({ title: 'The Weeknd - Blinding Lights (Official Audio)' });
  console.assert(s0.artist === 'The Weeknd' && s0.title === 'Blinding Lights', 'lyrics: song');

  async function load(m, k) {
    const r = await bridge.lyrics({ ...song(m), dur: m.dur || 0 }).catch(() => null);
    if (k === key) lines = parse(r && r.syncedLyrics);
  }

  function tick() {
    const m = state.media;
    const k = m && m.has && m.title ? `${m.title}|${m.artist}` : '';
    if (k !== key) {
      key = k;
      lines = [];
      if (k) load(m, k);
    }
    let i = -1;
    if (lines.length) {
      const p = mediaPos();
      while (i + 1 < lines.length && lines[i + 1].t <= p + 0.3) i++;
    }
    const now = i >= 0 ? lines[i].text : lines.length ? '♪' : '';
    const next = lines[i + 1] ? lines[i + 1].text : '';
    if (island.classList.contains('has-lyrics') !== lines.length > 0) {
      island.classList.toggle('has-lyrics', lines.length > 0);
      positionIsland(); // the notch is wider with lyrics: centre it again
    }
    // the open island grows for the lyrics on the Media tab only
    const tall = lines.length > 0 && state.tab === 'media';
    if (island.classList.contains('lyrics-tall') !== tall) {
      island.classList.toggle('lyrics-tall', tall);
      positionIsland();
    }
    if (now !== shown) {
      shown = now;
      pill.textContent = box.firstChild.textContent = now;
      box.lastChild.textContent = next;
    }
  }
  setInterval(tick, 250);
})();
