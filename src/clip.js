// The Clipboard page's rows (layered notch design): what a copied item shows in bold and what
// under it. Pure; tested by tests/clip.test.js.

/** A copied text -> [bold line, muted line]. A lone link leads with its site; other text with
 *  its first line, the rest joined on one line. */
function clipParts(text) {
  const t = text.trim();
  if (/^https?:\/\/\S+$/i.test(t)) {
    try {
      const u = new URL(t);
      if (u.host) {
        const rest = u.pathname + u.search + u.hash;
        return [u.host.replace(/^www\./, ''), rest === '/' ? '' : rest];
      }
    } catch { /* not a real address: shown as text below */ }
  }
  const lines = t.split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
  if (!lines.length) return ['(spaces)', ''];
  return [lines[0], lines.slice(1).join(' ').replace(/\s+/g, ' ')];
}

if (typeof module !== 'undefined') module.exports = { clipParts };
