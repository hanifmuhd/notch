# Tiny notch: rest small, peek on hover, open on click

Date: 2026-12-02. Status: draft for the owner's approval.
Builds on `main` at 744d182 (v1.5.1). Picture of every state: `docs/design/tiny-notch/notch-states.png`; the working animation: `docs/design/tiny-notch/working-options.gif` (option 3, Split, chosen); the lip ideas: `lip-ideas.gif` (A, B, C chosen, D skipped); the lip states: `lip-states.png`.

Marked **(owner)** = decided by the owner. Marked **(Claude's call)** = proposed by Claude; change freely.

## 1. Intent

The notch at the top of the screen covers part of the app behind it all day. The owner wants it to rest as a small black lip with no detail, so the app behind stays visible. The numbers come back only when the owner reaches for them, and the notch speaks up by itself only when something needs attention.

## 2. Goals, non-goals, anti-goals

Goals
- **Resting lip (owner):** a small black lip at the top centre, no numbers or text. 112 × 8 px with 4 px shoulders (back to 8 px: with no dot the line fits; Claude's call), the same attached silhouette as the big notch **(Claude's call)**.
- **Peek on hover (owner):** pointer on the lip at the top edge grows it into today's closed notch (ring, %, countdown). It goes back to the lip 2 s after the pointer leaves **(owner: "a few seconds"; 2 s is Claude's call)**. Hover no longer opens the full panel.
- **Open on click (owner):** a click on the lip or the peek opens today's full panel. Esc and clicking elsewhere close it, as today.
- **Working = Split (owner):** while a Claude session is working, the lip itself shows a thin blue light that runs from the middle to both ends, once every 3 s. No pod beside or below the notch.
- **Alerts pop up, option A (owner):** a session that needs you, a finished task, the usage alert or full, and a prayer banner make the notch grow by itself and show the message for its usual time (6 s; the prayer banner's own length), then go back to the lip.
- **Usage line, idea A (owner):** a 2 px line along the bottom of the lip, as long as the session % (track `--track`, fill cream). Amber at the alert level, red when full. Static, so it costs no CPU. Without numbers (no Claude, logged out, no data) the line is hidden.
- **Needs you pulls in, idea B (owner):** when a session needs you, amber light runs from both ends of the lip into the middle (the reverse of Split), three times, then stops.
- **Finished hop, idea C (owner):** when a task finishes, the lip gives one small spring bounce and a cream light closes inward. Once, then still.
- **Until you look (owner):** after a "needs you" pop, and after a prayer banner, the lip keeps a still amber glow under it until the panel is opened (owner chose the glow over dots, and the same glow for prayer). The glow blinks 3 times when it starts, then gives one soft blink every 30 s until the panel is opened (owner chose this over steady or nonstop); between blinks it is a static `box-shadow`. It replaces today's moon. Picture: `marks.png`, option 3.
- **Centre only (owner):** the Left/Right position goes; the notch is always in the middle. Saved `left`/`right` settings read as centre.

Non-goals
- Taskbar mode keeps its current look and behaviour **(Claude's call)**.
- No new settings beyond the one below; Screen, Stay behind windows, alerts and sounds are unchanged.

Anti-goals
- A lip that is hard to hit: the hover area is wider than the black, about 200 × 10 px **(Claude's call)**.
- Animation that costs CPU while idle: Split runs only while a session works, moves only `transform`/`opacity`, and rests between runs. Measure with `cpu.ps1` before and after; it must stay close to today's idle (~0.2–0.7 % of a core).
- Motion that ignores "reduce motion": Split becomes a still blue line, pops appear without the spring.
- Waking the lip as the pointer comes near (idea D, owner skipped it: it needs constant pointer watching).
- Losing what works today: hide in full screen, click-through beside the shape, keyboard (Enter opens, Esc closes), screen reader announcements, sounds.

## 3. Approaches

- **Fixed window, CSS states (chosen, Claude's call):** keep today's fixed 860 × 560 transparent window and Rust hit-test loop. The lip, peek and panel are three CSS states of the same shape; JS reports the visible shape's rect as today. Smooth, no window resizing.
- Resize the window per state: rejected, this caused the jumpy open that the ring redesign fixed.

## 4. What changes

- `src/notch.css`, `src/notch.js`: new resting state (`is-rest`), peek state (today's pill), open state (today's panel). Hover → peek after the existing 300 ms intent; leave → rest after 2 s; click → open. Usage line, Split, pull-in, finished hop and the amber glow. Remove the pod in top mode (sessions stay listed in the panel) and the `data-align` left/right styles.
- `src/settings.html/js`: drop the Position row.
- `src-tauri/src/placement.rs`, `settings.rs`: always centre; keep parsing old `position` values so saved files still load.
- Pop on alert: the notch peeks for the flash or banner duration even with the pointer away.
- Pops and lip animations fire on changes in the view: `vm.attention` rising (needs you), a finished flash, the session level crossing into alert or full, a prayer banner.
- **Motion over 5 s needs a way to stop it (antislop R-39):** a Settings switch "Animate while Claude works", on by default; off shows the still blue line and stops the 30 s glow blink (the glow stays still) **(Claude's call)**.
- README: describe the new behaviour; acceptance steps for rest, peek, open, Split, pops and the glow.

## 5. Left to the builder

- Exact easing and timing of lip ↔ peek (reuse the existing spring tokens).
- How the screen reader names the lip (reuse the pill's full aria-label).
- Keyboard focus ring on the lip.

## 6. Fixes from the design review (unslop-anything review, ui-ux-pro-max checks; Claude's calls, owner may veto)

- **The line follows the limit that stops you:** if the week is full, the line is red at full length; if the week is over its alert level, the line turns amber, even when the session is low.
- **Stale data:** when the numbers are old ("as of"), the line's fill is drawn at half opacity.
- **No numbers (logged out, no Claude Code):** the notch pops once with today's message when this starts, and keeps the amber glow until opened, so a plain lip never hides a problem.
- **A pop never steals a click:** a pop ignores clicks for its first 500 ms, so a click aimed at a browser tab is not caught by a notch that just appeared.
- **One meaning for glow:** Split is a plain light line with no glow; only the amber "look at me" state glows.
- **Cheap blinks:** the glow sits on a pseudo-element and the blinks animate only its opacity (not `box-shadow`); today's `breathe` changes the same way.
- **Visible scale:** the line's track is `#ffffff3d` instead of `#ffffff24`, so the end of the scale shows.
- Review report: `.unslop-anything/visits/2026-12-02-0032-tiny-notch-design.md` (git-ignored). Score before fixes 16/24.

## 7. Owner changes after 1.6.0

- The peek goes back to the lip as soon as the pointer leaves (was 2 s).
- Split runs every 1.2 s while Claude works, a pause of about 0.3 s (was one 900 ms run every 3 s). Owner chose this over no pause: CPU while working, debug build, was ~2% at 3 s, ~6% at 1.2 s, ~11% with no pause.
- Then (owner): each Split run lasts 1.4 s (was 0.9 s, too fast) and a new one starts every 1.5 s.
- Then (owner): at rest only the lip's own box (112 × 8 px) takes the pointer; the wider 200 × 10 strip caught clicks meant for browser tabs beside it.
