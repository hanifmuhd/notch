# Layered notch (Mac notch style), design

Owner approved 2026-12-16: mockup 2 with the taskbar section, `docs/design/mac-notch/v2.html` (mockups 1 and 3 kept for the record; the owner liked 2 best).

## Why
The owner found the panel "not nice": rows ran together and every page looked like plain text on black. They asked for a Mac notch app look (NotchNook, boring.notch) where every item sits on its own layer.

## Design
- **Shell:** black panel as now. Items sit on raised layers (`--layer #1c1c1e`, hover `#262629`, press `#2e2e32`, chosen `--layer-on`: blue 16% over the layer). Tile radius 18 (panel radius 30 minus 12 padding), gap 8.
- **Page names:** icons (Usage rings, Prayer moon, Sessions terminal, Music note, Clipboard board, PC screen); the open page is a pill with icon and name. Every tab keeps its name for screen readers. The sliding little lip under the names goes.
- **Usage:** Session and Week as two ring widgets side by side (%, resets in, amber "runs out" when it does), then the pace sentence and week chart in one layer, then projects (name, %, full bar under).
- **Prayer:** next prayer large with an "in 37m" chip; the day as an arc from the first to the last prayer with a marker per prayer and a sun where the day is now; names and times under the markers; the place under the layer.
- **Sessions:** one layer per session with a status chip. Needs you: amber layer and an amber "Jump to it" button (when its window is known). Others: the whole layer jumps. None: one layer with the message.
- **Music:** the layer takes the cover colour; bigger cover, title, artist, app; the sung lyric line and the next inside (lyrics on); progress, big controls, Lyrics button.
- **Clipboard:** one layer per copy. Links lead with the site (host bold, path muted); other text: first line bold, the rest muted. How long ago it was copied. Pictures as a wide preview. Copied: blue layer and check.
- **PC:** battery layer (battery glyph, %, text), CPU and Memory as rings, Network with a speed line of the last samples, weather layer (big temperature), microphone layer.
- **Taskbar:** the panel floats with all corners 24 and a thin edge. The capsule: usual as now; needs you gets an amber layer and edge; working a blue edge; tight: rings only.

## Calls made while building (builder's)
- Commands are not shown in a code font: telling a command from other text would be a guess.
- The week chart keeps its drawing; only its layer and colours change.
