// The Music page wave takes the album cover's colour, lifted so it shows on black.
// Run: node --test tests/
const test = require('node:test');
const assert = require('node:assert/strict');
const { tintOf } = require('../src/tint.js');

/** RGBA bytes for a cover made of the given pixels. */
const px = (...colours) => Uint8ClampedArray.from(colours.flatMap(([r, g, b]) => [r, g, b, 255]));

test('dark purple cover lifts to a light purple', () => {
  assert.equal(tintOf(px([40, 20, 70], [40, 20, 70])), 'hsl(264 55% 66%)');
});

test('greys and near-black are left out of the average', () => {
  // one red pixel among black and grey: the tint is the red's hue
  assert.match(tintOf(px([0, 0, 0], [128, 128, 128], [220, 40, 40], [10, 10, 10])), /^hsl\(0 /);
});

test('a bright colour keeps its lightness, capped so it is never white', () => {
  assert.equal(tintOf(px([250, 230, 120])), 'hsl(50 80% 72%)');
  assert.equal(tintOf(px([250, 245, 200])), 'hsl(54 80% 78%)'); // near-white pale yellow: capped at 78%, saturation at 80%
});

test('an all-grey cover has no tint', () => {
  assert.equal(tintOf(px([128, 128, 128], [20, 20, 20])), null);
});

test('a cover in two colours takes the bigger one, not the mix between them', () => {
  // three red pixels and two green: red, never the olive their average would be
  assert.match(tintOf(px([220, 30, 30], [220, 30, 30], [220, 30, 30], [30, 200, 30], [30, 200, 30])), /^hsl\(0 /);
});
