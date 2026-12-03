# Centred tabs Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Centre the page names and mark the current page with a sliding little lip.
**Architecture:** CSS for the row and lip; one JS function places the lip after `renderPages`.
**Tech Stack:** plain HTML/CSS/JS. **Spec:** `docs/superpowers/specs/2026-12-03-centred-tabs-design.md`

## Global Constraints
- Lip 18 x 4 px, `border-radius: 0 0 2px 2px`, ink colour; slide 300 ms `var(--spring)`; none with reduced motion; transform only.
- Branch `build/centred-tabs`.

## Review Focus
1. Opening the panel never shows the lip sliding in from the left.
2. Sessions appearing or going shifts the lip to the right name.
3. ← → page switching slides it; focus ring still visible.

---

### Task 1: centred tabs
- [ ] **Step 1: Failing check** (CDP script `tabs-check.js`): row is centred (left gap equals right gap within 1 px); lip centre equals the selected name's centre within 1 px; after `showPage('pc')` the lip's computed transition is on `transform`; on a fresh open the lip has the instant class. Run on today's build: FAIL (no lip, row left-aligned).
- [ ] **Step 2: Implement** `#tabs-lip` in `src/index.html`, styles in `src/notch.css`, `placeTabLip()` in `src/notch.js` called from `renderPages`.
- [ ] **Step 3: Verify**: check script passes; `node --test tests/*.test.js` and cargo tests green; GIF of a page switch sent to the owner; unslop-anything review.
- [ ] **Step 4: Commit** "Centre the page names and mark the current one with a sliding little lip".
