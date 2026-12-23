// my version: the System tab laid out like the Mac's Control Center. Sound and Display as two
// modules on the left, four numbers in a square on the right. The 1.7 pieces (brightness, CPU and
// memory meters, camera / mic in use) are moved in, not rebuilt, so their own scripts keep them up
// to date. The weather card goes (it is beside the clock); the clipboard moves to the Notes tab.
(() => {
  const sys = $('#v-system .sys');
  const ICON_VOL = '<svg class="s" viewBox="0 0 24 24"><path d="M11 5 6 9H2v6h4l5 4z"/><path d="M15.5 8.5a5 5 0 0 1 0 7"/></svg>';
  const ICON_SUN = '<svg class="s" viewBox="0 0 24 24"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M6.3 17.7l-1.4 1.4M19.1 4.9l-1.4 1.4"/></svg>';
  const cc = document.createElement('div');
  cc.className = 'cc';
  cc.innerHTML = `
    <div class="cc-mods">
      <div class="cc-mod" id="cc-sound"><small>Sound</small>
        <div class="cc-slider">${ICON_VOL}<div id="cc-vol" class="slider" role="slider" aria-label="Volume" aria-valuemin="0" aria-valuemax="100"><b class="fill"><i class="knob"></i></b></div><b id="cc-vol-pct"></b></div>
      </div>
      <div class="cc-mod" id="cc-display"><small>Display and privacy</small>
        <div class="cc-slider" id="cc-bright">${ICON_SUN}</div>
        <div class="cc-use"><span class="cc-quiet">Camera and mic not in use</span></div>
      </div>
    </div>
    <div class="cc-nums">
      <div class="cc-n"><small>Internet</small><div><b class="cc-big" id="cc-rx">—</b><div class="cc-sub" id="cc-net"></div></div></div>
      <div class="cc-n"><small>Battery</small><div><b class="cc-big" id="cc-bat">—</b><div class="cc-sub" id="cc-bat-sub"></div></div></div>
      <div class="cc-n" id="cc-cpu"><small>CPU</small><div></div></div>
      <div class="cc-n" id="cc-ram"><small>Memory</small><div></div></div>
    </div>`;
  sys.append(cc);

  // moved in: brightness, the meters, what uses the camera or mic
  $('#cc-bright').append($('#bright-slider'), $('#bright-val'));
  $('#cc-cpu > div').append($('#cpu-val'), $('#cpu-bar').parentElement);
  $('#cc-ram > div').append($('#ram-val'), $('#ram-bar').parentElement);
  $('#cc-display .cc-use').prepend($('#pv-apps'));
  for (const el of [$('#cpu-val'), $('#ram-val')]) el.classList.add('cc-big');
  $('#wx-card').hidden = true;
  $('.sys .meters').hidden = true;

  // a second volume slider, the same as the Media tab's
  const vol = makeSlider($('#cc-vol'), { onInput: setVolume });
  const pct = $('#cc-vol-pct');

  const rate = (b) => (b == null ? '—' : b < 50 ? '0 KB/s' : b < 1e4 ? `${(b / 1000).toFixed(1)} KB/s` : b < 1e6 ? `${Math.round(b / 1000)} KB/s` : `${(b / 1e6).toFixed(b < 1e7 ? 1 : 0)} MB/s`);
  console.assert(rate(1500) === '1.5 KB/s' && rate(2.5e6) === '2.5 MB/s' && rate(20) === '0 KB/s', 'system-cc: rate');
  bridge.onStats((s) => {
    if (s.rx === undefined) return;
    $('#cc-rx').textContent = `↓ ${rate(s.rx)}`;
    const ping = s.ping ?? null;
    const grade = ping == null ? '' : ping < 60 ? 'good' : ping <= 120 ? 'ok' : 'bad';
    $('#cc-net').innerHTML = `↑ ${rate(s.tx)}${ping == null ? '' : `, <em data-grade="${grade}">${ping} ms</em>`}`;
  });

  // each app's own volume (Windows' Volume mixer): "Apps" on the Sound card opens a panel over
  // the left column, one slider per app playing sound now
  const mixBtn = document.createElement('button');
  mixBtn.className = 'cc-mix-btn';
  mixBtn.textContent = 'Apps';
  $('#cc-sound small').append(mixBtn);
  const mixer = document.createElement('div');
  mixer.className = 'cc-mixer';
  mixer.hidden = true;
  mixer.innerHTML = `<div class="cc-mixer-head"><small>App volume</small><button class="mini-btn" aria-label="Close">${ICON_X}</button></div><div class="cc-mixer-list"></div>`;
  $('.cc-mods').append(mixer);
  mixer.querySelector('.mini-btn').addEventListener('click', () => { mixer.hidden = true; });
  async function openMixer() {
    const apps = (await bridge.audioApps?.().catch(() => null)) || [];
    const list = mixer.querySelector('.cc-mixer-list');
    list.innerHTML = apps.length ? '' : '<div class="cc-none">No app is playing sound now</div>';
    for (const a of apps) {
      const row = document.createElement('div');
      row.className = 'cc-mix-row';
      row.innerHTML = `<span dir="auto">${esc(a.name)}</span><div class="slider" role="slider" aria-label="${esc(a.name)} volume" aria-valuemin="0" aria-valuemax="100"><b class="fill"><i class="knob"></i></b></div><b></b>`;
      list.append(row);
      const pctEl = row.querySelector(':scope > b');
      const show = (v) => { pctEl.textContent = `${Math.round(v * 100)}%`; };
      let sendAt = 0;
      const s = makeSlider(row.querySelector('.slider'), {
        onInput: (v) => { show(v); if (Date.now() - sendAt > 60) { sendAt = Date.now(); bridge.audioAppSet(a.pid, v); } },
        onCommit: (v) => bridge.audioAppSet(a.pid, v),
      });
      s.set(a.muted ? 0 : a.vol);
      show(a.muted ? 0 : a.vol);
    }
    mixer.hidden = false;
  }
  mixBtn.addEventListener('click', openMixer);
  window.addEventListener('island:mode', (e) => { if (e.detail.mode !== 'expanded') mixer.hidden = true; });

  // the graphics card (nova-app gpu_watch: NVIDIA only), under the CPU; a toast when it runs hot
  const gpu = document.createElement('div');
  gpu.className = 'cc-sub';
  gpu.id = 'cc-gpu';
  gpu.hidden = true;
  $('#cc-cpu > div').append(gpu);
  const HOT = 85; // °C
  let hotShown = 0;
  bridge.onGpu?.((g) => {
    if (!g) return;
    gpu.hidden = false;
    gpu.innerHTML = `GPU ${Math.round(g.load)}%, <em data-grade="${g.temp >= HOT ? 'bad' : g.temp >= 75 ? 'ok' : 'good'}">${Math.round(g.temp)}°C</em>`;
    if (g.temp >= HOT && Date.now() - hotShown > 10 * 60e3) {
      hotShown = Date.now();
      showToast('gpu-hot', `The graphics card is hot: ${Math.round(g.temp)}°C`, `${Math.round(g.load)}%`, 0, 6000);
    }
  });

  navigator.getBattery?.().then((b) => {
    const show = () => {
      $('#cc-bat').textContent = `${Math.round(b.level * 100)}%`;
      $('#cc-bat-sub').textContent = b.charging ? (b.level >= 1 ? 'Full' : 'Charging') : 'On battery';
    };
    show();
    b.addEventListener('levelchange', show);
    b.addEventListener('chargingchange', show);
  });

  // where the sound plays and which mic listens: a button with the device now, a list on click
  const CHEVRON = '<svg class="s" viewBox="0 0 24 24"><path d="m6 9 6 6 6-6"/></svg>';
  function picker(kind, label, where) {
    const el = document.createElement('div');
    el.className = 'cc-pick';
    el.innerHTML = `<button class="cc-pick-btn" aria-haspopup="listbox"><span>${label}</span><b>…</b>${CHEVRON}</button><div class="cc-menu" role="listbox" hidden></div>`;
    where.append(el);
    const btn = el.querySelector('.cc-pick-btn');
    const menu = el.querySelector('.cc-menu');
    btn.addEventListener('click', async () => {
      const open = menu.hidden;
      for (const m of cc.querySelectorAll('.cc-menu')) m.hidden = true;
      if (open) { await refresh(); menu.hidden = false; }
    });
    menu.addEventListener('click', async (e) => {
      const item = e.target.closest('[data-id]');
      if (!item) return;
      menu.hidden = true;
      await bridge.audioSet?.(item.dataset.id);
      refresh();
    });
    return { kind, btn, menu };
  }
  const pickers = [picker('out', 'Plays on', $('#cc-sound')), picker('mic', 'Mic', $('#cc-display'))];
  async function refresh() {
    const d = await bridge.audioDevices?.().catch(() => null);
    if (!d) return;
    for (const p of pickers) {
      const list = d[p.kind] || [];
      p.btn.querySelector('b').textContent = (list.find((x) => x.on) || {}).name || 'None';
      p.menu.innerHTML = list.map((x) => `<div role="option" data-id="${esc(x.id)}" aria-selected="${x.on}" class="${x.on ? 'on' : ''}"><span>${esc(x.name)}</span><i></i></div>`).join('') || '<div class="cc-none">No devices</div>';
    }
  }
  refresh();
  // closing the island closes the lists; a device plugged in shows the next time the tab opens
  window.addEventListener('island:mode', (e) => {
    if (e.detail.mode !== 'expanded') for (const p of pickers) p.menu.hidden = true;
    else if (state.tab === 'system') refresh();
  });

  setInterval(() => {
    if (state.vol !== null && !vol.dragging) vol.set(state.vol);
    pct.textContent = state.vol === null ? '' : state.muted ? 'Muted' : `${Math.round(state.vol * 100)}%`;
    $('#cc-bright').hidden = $('#bright-row').hidden; // no brightness control on this screen
    cc.querySelector('.cc-quiet').hidden = !$('#pv-row').hidden;
    $('#pv-apps').hidden = $('#pv-row').hidden;
    island.classList.toggle('tab-system', state.tab === 'system');
  }, 300);
})();
