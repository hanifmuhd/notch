# Beat glow and quieter music for prayer alerts (design)

## Why

The owner wants the notch to feel alive while music plays (the glow follows the beat), and wants to hear a prayer alert over loud music.

## 1. Glow with the beat (Windows)

- **Setting:** Settings > Lyrics, "Glow with the beat", off by default (owner: "have at setting what on or off").
- **Where:** the glow under the notch at the top, and the edge glow around the capsule in the taskbar: the places the Claude glow uses today (owner picked option 1).
- **When:** only while a song plays and the panel is closed. It stops when paused, and does not move under Windows' reduce-motion setting.
- **Look:** swells on each bass hit and fades between hits, in the album picture's colour (the same colour as the Music layer). Claude's glow wins: while a session needs you, the amber glow shows instead.
- **How:** Notch listens to the sound the PC plays (WASAPI loopback of the default output device: what goes to the speakers, never the microphone). It measures low-frequency loudness about 30 times a second and sends one number (0 to 1) to the page. No sound is stored or sent anywhere. The capture runs only while the setting is on and music plays.
- **Cost bar:** a nonstop glow cost 5 to 9% of a core before (WebView2). Measure Notch plus its WebView2 processes with the glow running; it must stay near that or below, or the design comes back to the owner.
- **Platforms:** Windows now. The Mac needs screen-recording permission (left out); Ubuntu later if asked.

## 2. Quieter music during a prayer alert (Windows)

- **Setting:** Settings > Prayer, "Lower other sound during the alert", on by default (the owner asked for it; prayer alerts are already opt-in).
- **What:** when a prayer alert plays its sound, every other app's own volume (Windows per-app audio sessions, not the main volume) drops to 20% of what it was (owner chose 20%) over 0.3 s, and comes back over 1 s when the alert sound ends. Nothing happens when the prayer sound is Off.
- **Safety:** only volumes Notch lowered are restored, to exactly what they were. If an app's volume was changed by the user while lowered, that app is left alone. If Notch quits mid-alert it restores first on the way out.

## Approaches

- Beat: real loopback analysis (chosen: it follows the song) vs a steady pulse while playing (cheaper, not the beat; kept as fallback if the cost bar fails).
- Ducking: per-app session volumes (chosen: the main volume and Notch's own alert stay as they are) vs lowering the main volume (would lower the alert too).

## Left to the builder

The exact bass band and smoothing, the 30 updates a second ceiling, and how the page eases between numbers, as long as the cost bar holds.

## Update 2026-12-18: Beat or Loudness (owner)

- The switch is renamed **Glow with the music**, with **Follows: Beat | Loudness** under it (Beat by default), shown while the switch is on.
- **Beat** is the glow built above (bass hits, dark between).
- **Loudness** follows how loud the whole sound is (every band, not only bass): about 1/30 s windows, rising fast and falling over about a quarter second, scaled to the loudest moment lately, so a loud chorus is bright, a quiet verse dim, voice-only music glows too, and silence is dark.
- Changing Follows while music plays takes effect at once, without restarting the listener.
- The owner tried both on a demo page (sample with drums, then voice only) and wants both.
- The wider Settings regrouping (General, Claude, Prayer, Music, PC, About) is proposed separately and shown as a mockup before any change.
