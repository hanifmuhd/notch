const test = require('node:test');
const assert = require('node:assert');
const { clipParts } = require('../src/clip.js');

test('a link leads with its site, the rest of the address under it', () => {
  assert.deepStrictEqual(clipParts('https://www.tailscale.com/download/windows?x=1'), ['tailscale.com', '/download/windows?x=1']);
  assert.deepStrictEqual(clipParts('  http://example.com/  '), ['example.com', '']);
  assert.deepStrictEqual(clipParts('http://localhost:3000/api'), ['localhost:3000', '/api']); // the port is part of the site
});

test('other text: the first line, then the rest on one line', () => {
  assert.deepStrictEqual(clipParts('tailscale status\n100.80.212.54  mysql-server\n\nlinux  -'), ['tailscale status', '100.80.212.54 mysql-server linux -']);
  assert.deepStrictEqual(clipParts('\n\n  Selamat pagi  \n'), ['Selamat pagi', '']);
  assert.deepStrictEqual(clipParts('not a link: https://a.com'), ['not a link: https://a.com', '']);
});

test('text with no letters to show still says something', () => {
  assert.deepStrictEqual(clipParts('   \n '), ['(spaces)', '']);
  assert.deepStrictEqual(clipParts('https://'), ['https://', '']);
});
