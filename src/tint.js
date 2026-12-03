// The Music page wave's colour (now playing spec): the album cover's main colour, made light
// and clear enough to see on black. Pure; tested by tests/tint.test.js.

/** RGBA bytes of a small copy of the cover -> an hsl() colour, or null for a grey cover.
 *  Pixels are grouped by hue (12 groups of 30°, weighted by saturation) and the biggest group
 *  wins, so a red and green cover gives red, never the olive between them. */
function tintOf(px) {
  const groups = new Map();
  for (let k = 0; k < px.length; k += 4) {
    const [r, g, b] = [px[k], px[k + 1], px[k + 2]];
    if (Math.max(r, g, b) - Math.min(r, g, b) < 40 || Math.max(r, g, b) < 60) continue; // greys and near-black
    const [h, s] = hsl(r / 255, g / 255, b / 255);
    const key = Math.floor(h / 30) % 12;
    const t = groups.get(key) || { w: 0, r: 0, g: 0, b: 0, n: 0 };
    t.w += s; t.r += r; t.g += g; t.b += b; t.n++;
    groups.set(key, t);
  }
  if (!groups.size) return null;
  const top = [...groups.values()].reduce((a, b) => (b.w > a.w ? b : a));
  const [h, s, l] = hsl(top.r / top.n / 255, top.g / top.n / 255, top.b / top.n / 255);
  return `hsl(${h | 0} ${Math.min(Math.max(s, 55), 80) | 0}% ${Math.min(Math.max(l, 66), 78) | 0}%)`;
}

function hsl(r, g, b) {
  const mx = Math.max(r, g, b), mn = Math.min(r, g, b), l = (mx + mn) / 2, d = mx - mn;
  if (!d) return [0, 0, l * 100];
  const s = d / (1 - Math.abs(2 * l - 1));
  const h = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [(h * 60 + 360) % 360, s * 100, l * 100];
}

if (typeof module !== 'undefined') module.exports = { tintOf };
