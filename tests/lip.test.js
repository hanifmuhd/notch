// The resting lip's usage line and the alert events that make the notch pop (tiny notch spec).
// Run: node --test tests/
const test = require('node:test');
const assert = require('node:assert/strict');
const { lineOf, eventOf, beatListen } = require('../src/lip.js');

const lim = (used_pct, level = 'normal') => ({ used_pct, level });
const vm = (o = {}) => ({ pill: 'normal', session: lim(47), week: lim(30), attention: 0, needs: 0, flash: null, ...o });

test('line_session_only', () => {
  assert.deepEqual(lineOf(vm()), { hidden: false, pct: 47, level: 'normal', stale: false });
});

test('line_week_alert_turns_amber', () => {
  const l = lineOf(vm({ session: lim(20), week: lim(93, 'alert') }));
  assert.equal(l.level, 'alert');
  assert.equal(l.pct, 20);
});

test('line_week_full_wins', () => {
  const l = lineOf(vm({ session: lim(20), week: lim(100, 'full') }));
  assert.equal(l.level, 'full');
  assert.equal(l.pct, 100);
});

test('line_stale', () => {
  assert.equal(lineOf(vm({ pill: 'stale' })).stale, true);
});

test('line_hidden_when_logged_out', () => {
  for (const pill of ['logged_out', 'no_claude', 'no_data']) assert.equal(lineOf(vm({ pill })).hidden, true);
});

test('event_needs_beats_flash', () => {
  assert.equal(eventOf(vm(), vm({ attention: 1, needs: 1, flash: 'own needs you' })), 'needs');
});

test('event_finished', () => {
  assert.equal(eventOf(vm(), vm({ flash: 'own finished' })), 'finished');
});

test('event_alert_once', () => {
  const a = vm({ session: lim(91, 'alert') });
  assert.equal(eventOf(vm(), a), 'alert');
  assert.equal(eventOf(a, vm({ session: lim(92, 'alert') })), null);
  assert.equal(eventOf(a, vm({ session: lim(100, 'full') })), 'alert');
});

test('event_nodata_on_start', () => {
  assert.equal(eventOf(null, vm({ pill: 'logged_out' })), 'nodata');
  assert.equal(eventOf(vm({ pill: 'logged_out' }), vm({ pill: 'logged_out' })), null);
  assert.equal(eventOf(null, vm()), null);
});

test('event_no_reading_yet_is_quiet', () => {
  assert.equal(eventOf(null, vm({ pill: 'no_data' })), null);
  assert.equal(eventOf(vm(), vm({ pill: 'no_data' })), null);
});

test('event_first_numbers_are_not_a_crossing', () => {
  assert.equal(eventOf(vm({ pill: 'no_data' }), vm({ session: lim(93, 'alert') })), null);
  assert.equal(eventOf(null, vm({ session: lim(93, 'alert') })), null);
});

test('event_finished_is_not_needs', () => {
  // A finished session raises "needs a look" (attention) but nobody waits for you.
  assert.equal(eventOf(vm(), vm({ attention: 1, flash: 'own finished' })), 'finished');
  assert.equal(eventOf(vm(), vm({ attention: 1 })), null); // a short reply: no notice, no pop
});

test('event_needs_after_finished', () => {
  // A finished session then asks for you: attention stays 1, needs rises.
  assert.equal(eventOf(vm({ attention: 1 }), vm({ attention: 1, needs: 1, flash: 'own needs you' })), 'needs');
});

test('the beat glow listens only while it can be seen', () => {
  const base = { on: true, open: false, shown: true, reduced: false, playing: true };
  assert.equal(beatListen(base), true);
  for (const k of ['open', 'reduced']) assert.equal(beatListen({ ...base, [k]: true }), false);
  for (const k of ['on', 'shown', 'playing']) assert.equal(beatListen({ ...base, [k]: false }), false);
});
