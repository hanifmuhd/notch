// The open panel's pages (usage history spec 5.4): which exist, and which one opens.
// Pure functions; tested by tests/pages.test.js.

/** Usage always; Prayer while prayer times are on; Sessions while Task alerts are on or a row shows. */
function pagesOf(vm, tasksOn) {
  const pages = ['usage'];
  if (vm.prayer) pages.push('prayer');
  if (tasksOn === true || (vm.sessions && vm.sessions.length > 0)) pages.push('sessions');
  return pages;
}

/** A prayer alert opens Prayer, a waiting session opens Sessions, else the page used last. */
function pageFor({ pages, reason, last }) {
  const want = reason === 'prayer' ? 'prayer' : reason === 'needs' ? 'sessions' : last;
  return pages.includes(want) ? want : 'usage';
}

if (typeof module !== 'undefined') module.exports = { pagesOf, pageFor };
