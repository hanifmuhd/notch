// Which pages the open panel has, and which one opens (usage history spec 5.4).
// Run: node --test tests/*.test.js
const test = require('node:test');
const assert = require('node:assert/strict');
const { pagesOf, pageFor } = require('../src/pages.js');

const vm = (o = {}) => ({ prayer: null, sessions: [], ...o });

test('pages_usage_only', () => {
  assert.deepEqual(pagesOf(vm(), false), ['usage']);
  assert.deepEqual(pagesOf(vm(), null), ['usage']); // task alerts not read yet
});

test('pages_all', () => {
  assert.deepEqual(pagesOf(vm({ prayer: {} }), true), ['usage', 'prayer', 'sessions']);
  assert.deepEqual(pagesOf(vm({ sessions: [{}] }), false), ['usage', 'sessions']); // a row still shows
});

test('open_on_prayer_for_banner', () => {
  assert.equal(pageFor({ pages: ['usage', 'prayer', 'sessions'], reason: 'prayer', last: 'sessions' }), 'prayer');
});

test('open_on_sessions_when_needed', () => {
  assert.equal(pageFor({ pages: ['usage', 'prayer', 'sessions'], reason: 'needs', last: 'usage' }), 'sessions');
  assert.equal(pageFor({ pages: ['usage'], reason: 'needs', last: 'usage' }), 'usage');
});

test('open_last_page', () => {
  assert.equal(pageFor({ pages: ['usage', 'prayer'], reason: null, last: 'prayer' }), 'prayer');
});

test('fallback_to_usage_when_last_gone', () => {
  assert.equal(pageFor({ pages: ['usage'], reason: null, last: 'prayer' }), 'usage');
  assert.equal(pageFor({ pages: ['usage', 'prayer'], reason: null, last: null }), 'usage');
});
