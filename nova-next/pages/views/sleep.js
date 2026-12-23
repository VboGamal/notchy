// my version: tells the app the island's shape, when the page's next timer fires (a dhikr card,
// the prayer alert 10 minutes before and at the adhan) and whether it may sleep at all (no timer
// running, no radio, nothing on screen), so the app can close the page while nothing shows
// (nova-app sleep.rs) and make it again in time.
(() => {
  let mode = '';
  function report() {
    const now = Date.now();
    const prayer = window.nextPrayerAt?.() || 0;
    const times = [
      feat('reminders') ? window.reminderNextAt?.() || 0 : 0,
      prayer ? prayer - 10 * 60e3 - 5e3 : 0, // the "in 10 minutes" toast
      prayer,
    ].filter((t) => t > now);
    // a song playing keeps it awake: in a player in front it shows nothing, yet would wake it again
    const busy = timerActive() || state.radio?.on || state.media?.playing || state.sceneUntil > now || state.reminderUntil > now || state.pinned;
    bridge.islandMode?.({ mode: mode || lastMode, next: times.length ? Math.min(...times) : 0, may: !busy });
  }
  window.addEventListener('island:mode', (e) => { mode = e.detail.mode; report(); });
  setInterval(report, 5000);
})();
