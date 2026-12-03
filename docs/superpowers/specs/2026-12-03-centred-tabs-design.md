# Centred page names with a little lip: design

Status: approved in conversation by the owner, 2026-12-03 (option B of `docs/design/tabs/options.png`).

## Why
The owner wants the page names (Usage, Prayer, Sessions, Music, PC) centred and redesigned, with a little animation.

## Approaches
- A. Underline the width of the word on a hairline: closest to today.
- **B. Little lip (chosen):** a short bar shaped like the notch's resting lip (18 x 4 px, rounded bottom corners) under the current page; the notch's own mark.
- C. Segmented track with a sliding capsule: most switch-like, heavier.

## Design
- Names centred, 20 px apart; current page in ink, others faint (unchanged colours); the old underline goes.
- One lip element in the tab row, moved with `transform` to the centre of the current name; it slides with the existing spring (`--spring`, 300 ms) when the page changes while the panel is open, and jumps without motion when the panel opens or the row first appears. No transition with reduced motion.
- Anti-goals: no motion when nothing was asked; no layout animation (transform only).
