# Lyrics at the notch: design

Date: 2026-12-15. Source: the owner's answers in the 2026-12-15 brainstorm. Lines marked *(Claude's call)* were proposed by Claude and accepted with the rest ("nothing missing"), not asked for by the owner.

## Intent

While a song plays, the owner wants to follow its lyrics at the top of the screen without opening any player or tab. Reference for how good lyrics work: Navi Lyrics (Chrome extension: LRCLIB only, matched by title, artist, album and length, cached per song). The owner plays music in Noctis (noctisapp.cc, local files) and in YouTube Music, Spotify and Apple Music. Noctis has good lyrics but the owner does not like how it shows them.

## Goals

- Two lines float under the notch's resting lip: the line being sung (bright) and the next line (dim).
- The words never catch the pointer: hovering them does nothing, and clicks reach the app underneath.
- A box behind the words whose darkness is set in Settings.
- Works for every player Notch already reads: Noctis, YouTube Music, Spotify, Apple Music (app or web).

## Non-goals (first version)

- Switching to another lyrics version or adjusting the timing (Navi's thumbs-down and offset). Possible later, on the Music page.
- Translation, karaoke word-by-word highlight, skins.
- Untimed (plain) lyrics: nothing is shown for them.
- Taskbar placement *(Claude's call)*: lyrics show only when the notch is at the top of the screen.
- Mac: the Mac build has no Music page.

## Anti-goals

- Lyrics must never block clicks or open the notch.
- Nothing extra runs while lyrics are off.

## What the owner sees

- Settings gets a new group **Lyrics** (between PC and About):
  - checkbox **Show lyrics at the notch**, off by default *(Claude's call: turning it on sends song names to LRCLIB)*;
  - slider **Background**, 0% to 90% in steps of 5, default 65% *(Claude's call; first 40%, raised on 2026-12-15 because 40% over a white page is 2.5:1, below WCAG AA; 65% is the lowest where both lines pass)*. 0% = words only, with a soft text shadow;
  - hint: "Lyrics come from Noctis when it plays, otherwise from LRCLIB, which gets the song's title and artist. The words never catch the pointer."
- While a song with timed lyrics plays: the two lines sit centred under the lip (mock: `docs/design/lyrics/floating.html`, `floating.png`). Current line 14 px bold cream; next line 12 px, cream at 80%. Lines that are too long end in "…". On a line change, the lines swap with a short fade (none with reduced motion).
- Hovering the lip still opens the notch as today. While the notch peeks (grows on hover), the lyrics slide down to sit under the peek. While the panel is open, the lyrics hide *(Claude's call, accepted)*.
- Hidden when: paused, nothing playing, no timed lyrics found, panel open, full screen (the notch already hides), lyrics off, the notch hidden from the tray.

## Where the lyrics come from

1. **Noctis Local API** when Noctis is the player: Noctis counts as the player when its Local API answers and says it is playing, whatever Windows lists as the current media session *(Claude's call: the docs do not say whether Noctis reports itself to Windows' media controls)*. The owner turns on Noctis > Settings > Account & Devices > Local API. Notch reads the port and token from Noctis's discovery file (`%APPDATA%\Noctis\local-api.json` on Windows, `~/.config/Noctis/local-api.json` on Linux), connects to `127.0.0.1` only, and uses `GET /api/v1/lyrics/current` (timed lines) plus the play position (`/now-playing` or the `/events` stream). Exact timing, Noctis's own sources (LRCLIB, NetEase, .lrc files).
2. **LRCLIB** (lrclib.net, free, no key) for every other player, and for Noctis when its Local API is off or has no timed lyrics *(Claude's call)*. Ask `GET /api/get` with title, artist, album and length when known; when the player gives no length (Apple Music web) or that finds nothing, `GET /api/search` by title and artist and take the first result that has timed lyrics. Fetched through Windows' curl like the weather and prayer downloads.
3. **Cache**: each song's result (lyrics or "none found") is saved on disk, keyed by player-independent title + artist + length, last 400 songs (Navi's number). A song is looked up once. "None found" is retried after a day *(Claude's call)*.

## Timing

- Noctis: its own position.
- Other players: Windows' media timeline (Position, last updated time, StartTime/EndTime), as the removed time bar did (git `b595444` removed `position_ms` and `timeline_trusted`; bring them back). The page counts forward between readings while playing.
- Players whose timeline is not trusted (Apple Music web app: no length, frozen position): count from when the song started playing, pausing the count while paused. Can drift after a seek; accepted by the owner.
- Linux: MPRIS `Position` the same way.

## Constraints from the current app

- The notch window is a fixed 860x560 transparent window; only the rectangles the page reports (`set_hit_rects` in `src/notch.js`) take the mouse. The lyrics element is simply never reported, which gives click-through on Windows and Linux with no new code there.
- Music is read today only while the Music page is open (every 2 s). With lyrics on, it must also be read while the notch is closed and a song is playing. Polling cost was measured before at about 1% CPU with the page open; keep the tick at 2 s and count position locally between ticks *(Claude's call)*.
- New network host: lrclib.net (and 127.0.0.1 for Noctis). Only title, artist, album and length are sent. Note it in README's privacy part and the security audit.
- Every release attaches Windows + Linux builds; the Mac branch is not affected.

## Approaches considered

1. Noctis only: exact, least code, but only one player. Rejected by the owner: "I want all apps".
2. LRCLIB only (Navi-style): every player, but Noctis's better lyrics and exact timing unused.
3. **Both: Noctis when it plays, LRCLIB for the rest. Picked by the owner.**

Look: options A (lyrics pill), B (floating words), C (pill with cover) in `docs/design/lyrics/options.png`. **Owner picked B, with the adjustable background and click-through.**

## Left to the builder

- Exact file layout (a new `lyrics.rs` beside `media.rs` is expected), cache file format, curl arguments.
- How the page learns the current line (send the timed lines once per song and let the page pick the line from the position, or send the line each tick).
- Matching tolerance for LRCLIB results (Navi's details are not public).
- Which Noctis endpoint gives the position most cheaply; check against a running Noctis.
- Check before building that the Spotify app and a YouTube Music tab still report a correct timeline to Windows.
