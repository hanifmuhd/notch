# Sound when Claude finishes: design

Status: approved in conversation by the owner, 2026-12-03 ("approve": keep the 1-minute rule).

## Why
The owner wants to hear when Claude finishes. Found: the "Claude finished" notification always arrived silent (the Windows notification library marks a toast without a chosen sound as silent); the bell the owner remembered was Notch's "Claude needs you" chime.

## Approaches
1. **Notch plays its own bell (chosen):** same sound system as "needs you" and prayer, one switch, works with the notch hidden.
2. Give the Windows notification a sound: a fixed Windows sound, separate from the bell choice, plays even when the notch's own sound is off. Rejected: two sound systems.

## Design
- When a session finishes and the reply took 1 minute or more (the rule the notification already uses), Notch plays the chosen bell.
- Settings → Sounds: "Claude finishes": Bell (default) or Off (`finished_sound`, a `SoundChoice`; "file" is not offered).
- Rules as today: a bell never cuts into a prayer sound; opening the notch stops it.
- Rust tells the page with a `finished` event when a finished notice is made; `Notice` gains `finished: bool`.
