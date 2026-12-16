# Lyric break dots, a clearer Clipboard page, and pictures (short design)

Owner request 2026-12-16, after testing the lyrics build. Approved as written below.

## Why
- During a music break the lyrics box just vanished; Apple Music and Noctis show three dots, which tell you the song goes on and when words come back.
- The Clipboard page read like one paragraph: rows had no visible edges.
- Screenshots (Snipping Tool, Print Screen) are in Win+V but were missing from the page.

## Design
- **Dots:** shown in a break of 3 s or more (an empty timed line) and in the intro before the first line. Three dots fill one by one over the break, the third just before the words return; the next line shows dimmed under them. Reduced motion: dots stay still.
- **Clipboard rows:** plain rows with hairlines between them (the owner's list style, no floating cards), a little more room per row, text still two lines.
- **Pictures:** a small preview (about 72 px tall). A click copies the picture (Ctrl+V pastes it). Each preview is made once while the page is open; nothing is saved.
- **Same text twice:** shown once (the newer copy).
- Still 10 items, newest first, Windows only.

## Approaches
- Pictures: (a) send each preview with every 2 s answer; (b) the list says which items are pictures and the page asks for each preview once (chosen: far less data every 2 s).
- Rows: cards (Win+V) or hairline rows (chosen: matches the owner's taste and the narrow panel).

## Not in this version
Files and other formats, pinning, deleting.

## First step
A spike checks that Notch can read a picture from the history and shrink it. If not, stop and tell the owner.
