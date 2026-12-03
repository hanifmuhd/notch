# Music page: design

Status: approved in conversation by the owner, 2026-12-02 (option 1: always shown). Follows `2026-12-02-now-playing-and-mic-dot-design.md`.

## Why
The owner wants music on its own page, not inside PC.

## Goals, non-goals, anti-goals
- Goals: a **Music** page named between Sessions and PC (`Usage · Prayer · Sessions · Music · PC`), always present, holding the Now playing section unchanged (picture, song, artist, app, ⏮ ⏯ ⏭, time bar). With no player: "Nothing playing. Music from Spotify, Apple Music or YouTube Music shows here, from the app or from Chrome or Edge." PC keeps battery, CPU/memory/network, weather and the mic/camera line.
- Non-goals: a Settings switch to hide Music; changing how the panel picks its opening page (still the page used last).
- Anti-goals: any music check while the Music page is closed.

## Approaches
1. **Always shown, checked only while open (chosen by the owner).** No background work; the tab row never changes with music.
2. Shown only while something plays: needs Windows' session-changed events in the background and a tab row that shifts. Rejected by the owner.

## Design
- `pages.js`: `pagesOf` adds `'music'` before `'pc'`.
- Rust: new command `media_now() -> Option<MediaView>`; `pc_stats` no longer reads media (`PcView.media` removed), so the PC page is cheaper.
- Page script: the Music page asks `media_now` every 2 s while open (same one-at-a-time rule), the 1 s bar timer runs only then; buttons and the bar ask again after a press. A focused button whose player goes away hands focus to the Music tab.
- Empty state shown only after the first answer says nothing plays.

## Apple Music web app (2026-12-03, owner's choice)
Tested on the owner's PC: the Apple Music web app (installed from Chrome or Edge) reports the time of its whole queue as one stream (position never resets at a song change, length grows as it loads), some songs send no times, and a jump lands right but pauses the song and freezes the times. Working out real times (song-change offsets plus Apple's search for the length) was possible but dragging stays unreliable, so the owner chose to hide the time bar for this player only (`media::timeline_trusted`). Other players keep the bar and dragging.

## No time bar for any player (2026-12-03, owner's choice)
After the Apple Music findings the owner chose to drop the time bar for every player, not only Apple Music: the Music page shows the picture, song, artist, app and the three buttons. The timeline reading, the jump command and their code were removed.
