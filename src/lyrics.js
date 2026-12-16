// The lyric line under the notch (lyrics design): which line plays, and the clock the page
// keeps between the 2 s answers. Pure functions; tested by tests/lyrics.test.js.

/** The index of the last line that has started by `ms`; -1 before the first. */
function lineAt(lines, ms) {
  let i = -1;
  while (i + 1 < lines.length && lines[i + 1].ms <= ms) i++;
  return i;
}

/** A break worth three dots at `ms`: the intro before the first line, or an empty line, lasting
 *  3 s or more and followed by words. `{ from, to }` in ms, else null. */
function breakAt(lines, ms) {
  const i = lineAt(lines, ms);
  const next = lines[i + 1];
  if (!next || (i >= 0 && lines[i].text)) return null;
  const from = i >= 0 ? lines[i].ms : 0;
  return next.ms - from >= 3000 ? { from, to: next.ms } : null;
}

/** The clock after an answer `{ song, playing, pos_ms }` at `now`: the player's position when it
 *  gives one; else a new song starts from 0 and the same song keeps counting (frozen while paused). */
function clockNext(prev, answer, now) {
  const base = answer.pos_ms != null ? answer.pos_ms
    : prev && prev.song === answer.song ? clockMs(prev, now)
      : 0;
  return { song: answer.song, base, at: now, playing: !!answer.playing };
}

/** Where the song is at `now`, in ms. */
function clockMs(clock, now) {
  return clock.base + (clock.playing ? now - clock.at : 0);
}

/** Answers come every 2 s: a clock not refreshed for 5 s (the panel was open, the notch hidden,
 *  Notch busy) may belong to another song, so the words wait for the next answer. */
function isFresh(clock, now) {
  return !!clock && now - clock.at <= 5000;
}

/** What Settings says about the playing song's lyrics, from a `lyrics_now` answer (null: nothing plays). */
function statusText(answer) {
  if (!answer) return 'Nothing is playing.';
  return {
    found: 'Showing timed lyrics for the playing song.',
    looking: 'Looking up lyrics for the playing song…',
    none: 'No timed lyrics found for this song. Not every song has them.',
    offline: "Couldn't reach LRCLIB. Trying again in a minute.",
    paused: 'The song is paused. Lyrics are looked up once it plays.',
  }[answer.status] || '';
}

if (typeof module !== 'undefined') module.exports = { breakAt, lineAt, clockNext, clockMs, isFresh, statusText };
