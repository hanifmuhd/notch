// Which pages the open panel has, and which one opens (usage history spec 5.4).
// Run: node --test tests/*.test.js
const test = require('node:test');
const assert = require('node:assert/strict');
const { pagesOf, pageFor, waitingSession } = require('../src/pages.js');

const vm = (o = {}) => ({ prayer: null, sessions: [], ...o });

test('pages_usage_and_pc', () => {
  assert.deepEqual(pagesOf(vm(), false), ['usage', 'music', 'pc']);
  assert.deepEqual(pagesOf(vm(), null), ['usage', 'music', 'pc']); // task alerts not read yet
});

test('pages_all', () => {
  assert.deepEqual(pagesOf(vm({ prayer: {} }), true), ['usage', 'prayer', 'sessions', 'music', 'pc']);
  assert.deepEqual(pagesOf(vm({ sessions: [{}] }), false), ['usage', 'sessions', 'music', 'pc']); // a row still shows
});

test('pages_clipboard_after_music_on_windows', () => {
  assert.deepEqual(pagesOf(vm(), false, true), ['usage', 'music', 'clip', 'pc']);
  assert.deepEqual(pagesOf(vm(), false, false), ['usage', 'music', 'pc']); // Ubuntu has no history to read
});

test('open_on_prayer_for_banner', () => {
  assert.equal(pageFor({ pages: ['usage', 'prayer', 'sessions'], reason: 'prayer', last: 'sessions' }), 'prayer');
});

test('open_on_sessions_when_needed', () => {
  assert.equal(pageFor({ pages: ['usage', 'prayer', 'sessions'], reason: 'needs', last: 'usage' }), 'sessions');
  assert.equal(pageFor({ pages: ['usage'], reason: 'needs', last: 'usage' }), 'usage');
});

test('open_on_music_when_used_last', () => {
  assert.equal(pageFor({ pages: ['usage', 'music', 'pc'], reason: null, last: 'music' }), 'music');
});

test('open_last_page', () => {
  assert.equal(pageFor({ pages: ['usage', 'prayer'], reason: null, last: 'prayer' }), 'prayer');
});

test('fallback_to_usage_when_last_gone', () => {
  assert.equal(pageFor({ pages: ['usage', 'pc'], reason: null, last: 'prayer' }), 'usage');
  assert.equal(pageFor({ pages: ['usage', 'pc'], reason: null, last: 'pc' }), 'pc');
  assert.equal(pageFor({ pages: ['usage', 'prayer'], reason: null, last: null }), 'usage');
});

test('reason_prayer_only_while_unseen', () => {
  const { reasonFor } = require('../src/pages.js');
  assert.equal(reasonFor({ flash: { prayer: true, seen: false }, moon: false, attention: 0 }), 'prayer');
  // opened once during the banner: the next open goes back to the page you chose
  assert.equal(reasonFor({ flash: { prayer: true, seen: true }, moon: false, attention: 0 }), null);
  assert.equal(reasonFor({ flash: null, moon: true, attention: 0 }), 'prayer');
  assert.equal(reasonFor({ flash: null, moon: false, attention: 2 }), 'needs');
  assert.equal(reasonFor({ flash: null, moon: false, attention: 0 }), null);
});

test('mac_has_no_music_or_pc', () => {
  assert.deepEqual(pagesOf(vm({ prayer: {} }), true, false, true), ['usage', 'prayer', 'sessions']);
  assert.deepEqual(pagesOf(vm(), false, false, true), ['usage']);
});

test('click_jumps_to_the_newest_waiting_window', () => {
  const s = (id, status, since_ms, can_jump = true) => ({ id, status, since_ms, can_jump });
  assert.equal(waitingSession([s('a', 'needs_you', 100), s('b', 'needs_you', 300), s('c', 'working', 900)]).id, 'b');
  assert.equal(waitingSession([s('a', 'needs_you', 100), s('b', 'needs_you', 300, false)]).id, 'a'); // b has no window noted
  assert.equal(waitingSession([s('c', 'working', 900)]), null);
  assert.equal(waitingSession(undefined), null);
});
