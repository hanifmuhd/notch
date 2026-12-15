// The lyric line under the notch (lyrics design): which line plays, by a clock the page keeps
// between the 2 s answers. Run: node --test tests/*.test.js
const test = require('node:test');
const assert = require('node:assert/strict');
const { lineAt, clockNext, clockMs, isFresh } = require('../src/lyrics.js');

const lines = [{ ms: 1000, text: 'a' }, { ms: 3000, text: 'b' }];

test('line_at_basic', () => {
  assert.deepEqual([500, 1000, 2999, 3000, 99999].map((ms) => lineAt(lines, ms)), [-1, 0, 0, 1, 1]);
  assert.equal(lineAt([], 5000), -1);
});

test('line_at_handles_seek_back', () => {
  let c = clockNext(null, { song: 's', playing: true, pos_ms: 60000 }, 0);
  assert.equal(lineAt(lines, clockMs(c, 0)), 1);
  c = clockNext(c, { song: 's', playing: true, pos_ms: 1500 }, 2000);
  assert.equal(clockMs(c, 2000), 1500);
  assert.equal(lineAt(lines, clockMs(c, 2000)), 0);
});

test('clock_counts_from_song_start_without_position', () => {
  let c = clockNext(null, { song: 's', playing: true, pos_ms: null }, 0);
  assert.equal(clockMs(c, 5000), 5000);
  c = clockNext(c, { song: 's', playing: true, pos_ms: null }, 2000); // same song, no position: keeps counting
  assert.equal(clockMs(c, 5000), 5000);
});

test('clock_freezes_while_paused', () => {
  let c = clockNext(null, { song: 's', playing: true, pos_ms: null }, 0);
  c = clockNext(c, { song: 's', playing: false, pos_ms: null }, 4000);
  assert.equal(clockMs(c, 9000), 4000);
  c = clockNext(c, { song: 's', playing: true, pos_ms: null }, 9000);
  assert.equal(clockMs(c, 10000), 5000);
});

test('clock_resets_on_new_song', () => {
  let c = clockNext(null, { song: 's', playing: true, pos_ms: null }, 0);
  c = clockNext(c, { song: 't', playing: true, pos_ms: null }, 70000);
  assert.equal(clockMs(c, 71000), 1000);
  c = clockNext(c, { song: 'u', playing: true, pos_ms: 30000 }, 80000);
  assert.equal(clockMs(c, 80000), 30000);
});

test('clock_goes_stale_without_answers', () => {
  const c = clockNext(null, { song: 's', playing: true, pos_ms: 1000 }, 0);
  assert.equal(isFresh(c, 4000), true);
  assert.equal(isFresh(c, 6001), false);
  assert.equal(isFresh(null, 0), false);
});

test('status_text_names_cause_and_next_step', () => {
  const { statusText } = require('../src/lyrics.js');
  assert.equal(statusText(null), 'Nothing is playing.');
  assert.equal(statusText({ status: 'found' }), 'Showing timed lyrics for the playing song.');
  assert.equal(statusText({ status: 'looking' }), 'Looking up lyrics for the playing song…');
  assert.match(statusText({ status: 'none' }), /^No timed lyrics found for this song\./);
  assert.match(statusText({ status: 'offline' }), /LRCLIB.*a minute/);
  assert.match(statusText({ status: 'paused' }), /paused/);
});
