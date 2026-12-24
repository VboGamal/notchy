// what this app does not do yet is not offered
document.addEventListener('DOMContentLoaded', () => {
  const can = new Set(CAN);
  const hide = (e) => e && e.style.setProperty('display', 'none', 'important');
  document.querySelectorAll('[data-feature]').forEach((e) => can.has(e.dataset.feature) || hide(e.closest('.row, .chip')));
  document.querySelectorAll('[data-needs]').forEach((e) => e.dataset.needs.split(' ').every((k) => can.has(k.replace('!', ''))) || hide(e));
  document.querySelectorAll('#startup-row, #startup-store-row, #update-row, #update-check-row, .row:has([data-orient]), .row:has([data-general-action]), .row:has([data-general]), .row.soon, .adhan-row, #tabs-warn, .row:has(#open-log), .row:has(#bridge-state)').forEach(hide);
  const gone = (e) => getComputedStyle(e).display === 'none';
  document.querySelectorAll('.page').forEach((p) => {
    p.classList.add('on');
    p.querySelectorAll('.group').forEach((g) => [...g.querySelectorAll('.row, .chip')].every((r) => r.style.display === 'none') && hide(g));
    const none = [...p.querySelectorAll('.group')].every((g) => g.style.display === 'none');
    p.classList.remove('on');
    if (none || ['themes-page', 'widgets', 'plugins', 'support', 'more'].includes(p.id)) {
      hide(p);
      hide(document.querySelector(`.side a[data-page="${p.id}"]`));
    }
  });
  document.querySelector('.side a.on')?.click();
});