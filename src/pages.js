// The open panel's pages (usage history spec 5.4): which exist, and which one opens.
// Pure functions; tested by tests/pages.test.js.

/** Usage always; Prayer while prayer times are on; Sessions while Task alerts are on or a row
 *  shows; Music and PC always (music page design, PC page design), except on the Mac, which
 *  has neither (macOS port design). */
function pagesOf(vm, tasksOn, clip, mac = false) {
  const pages = ['usage'];
  if (vm.prayer) pages.push('prayer');
  if (tasksOn === true || (vm.sessions && vm.sessions.length > 0)) pages.push('sessions');
  if (mac) return pages;
  pages.push('music');
  if (clip) pages.push('clip'); // Windows' clipboard history; Ubuntu has none
  pages.push('pc');
  return pages;
}

/** A prayer alert opens Prayer, a waiting session opens Sessions, else the page used last. */
function pageFor({ pages, reason, last }) {
  const want = reason === 'prayer' ? 'prayer' : reason === 'needs' ? 'sessions' : last;
  return pages.includes(want) ? want : 'usage';
}

/** Why the panel opens: an unseen prayer banner or the moon → 'prayer'; a session that waits or
 *  finished → 'needs'; else null (the page used last). A banner already seen once does not pull
 *  the next open back to Prayer. */
function reasonFor({ flash, moon, attention }) {
  if ((flash && flash.prayer && !flash.seen) || moon) return 'prayer';
  return attention > 0 ? 'needs' : null;
}

/** The session a click on the notch jumps to: the newest that needs you and has a window noted. */
function waitingSession(sessions) {
  const ready = (sessions || []).filter((r) => r.status === 'needs_you' && r.can_jump);
  return ready.reduce((a, r) => (!a || r.since_ms > a.since_ms ? r : a), null);
}

if (typeof module !== 'undefined') module.exports = { pagesOf, pageFor, reasonFor, waitingSession };
