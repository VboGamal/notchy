// my version: the microphone muted (Ctrl+Alt+K from anywhere, or muted elsewhere): a red crossed
// mic on the closed notch for as long as it is, and a toast when it changes.
(() => {
  const mark = document.createElement('i');
  mark.className = 'mic-mark';
  mark.setAttribute('aria-hidden', 'true');
  mark.innerHTML = '<svg class="s" viewBox="0 0 24 24"><rect x="9" y="2" width="6" height="12" rx="3"/><path d="M5 10a7 7 0 0 0 11.5 5.4M19 10a7 7 0 0 1-.6 2.8M12 17v4"/><path d="M3 3l18 18"/></svg>';
  $('#island .clip').append(mark);

  let known = null;
  bridge.onMicMuted?.((v) => {
    const on = !!v?.on;
    if (on !== island.classList.contains('mic-off')) {
      island.classList.toggle('mic-off', on);
      positionIsland(); // the notch is a little wider with the mark
    }
    // a toast when it changes (and always for the key, so a press is never silent)
    if ((known !== null && known !== on) || v?.key) {
      showToast(on ? 'mic-off' : 'mic-on', on ? 'Microphone muted' : 'Microphone on', 'Ctrl+Alt+K', 0, 2200);
    }
    known = on;
  });
})();
