# Lyrics text size and colour (short design)

**Why:** the owner wants lyrics easier to read from a distance and to match their setup.

**What:** two settings in Settings > Lyrics, under Background, shown only while Lyrics is on.

- **Text size:** segmented Small / Medium / Large (like Bell). Sung line 13 / 15 / 18 px, next line 11 / 12 / 14 px. Medium is today's look and the default. The box keeps its width, so long lines end in "…" sooner at Large.
- **Colour:** swatches White plus the six light colours (amber, green, teal, blue, purple, pink), like the glow swatches. White is today's look and the default. Only the sung line takes the colour; the next line stays soft grey so the sung one still stands out (owner chose this).
- Both apply at the top and above the taskbar capsule, the moment they are picked. Unknown values in the settings file fall back to the defaults.

**Approaches considered:** a size slider (rejected: three steps are easier to pick and keep text at 11 px or more); colour on both lines (owner chose sung line only); a free colour picker (rejected: the six checked colours already pass on the notch's dark box).

**Anti-goal:** text that is hard to read. Each colour is checked for contrast at the default 65% background over a white page.
