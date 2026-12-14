# Selangor Districts Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Selangor users can pick one of the nine 2027 districts and get the Mufti's official times, released as 1.13.4 before 1 January 2027.

**Architecture:** The official PDFs are turned into one small text file bundled in the binary. `fetch_month` serves a district's month from it in JAKIM's JSON shape, so the cache, parser and alerts are unchanged. Months outside the data fall back to e-solat with the district's old zone.

**Tech Stack:** Rust (Tauri 2), Python 3 + pypdf (one-off tool, scratch venv only), plain JS.

**Spec:** `docs/superpowers/specs/2026-12-14-selangor-districts-design.md`

## Global Constraints

- District codes and names, in this order: SGRD01 Hulu Selangor, SGRD02 Gombak, SGRD03 Petaling, SGRD04 Hulu Langat, SGRD05 Sepang, SGRD06 Sabak Bernam, SGRD07 Kuala Selangor, SGRD08 Klang, SGRD09 Kuala Langat.
- Old zone per district: SGRD01–05 → SGR01, SGRD06–07 → SGR02, SGRD08–09 → SGR03.
- The official PDF is the source of truth; the waktu-solat/malaysia copy is only a cross-check.
- Note text, exactly: "Selangor uses districts from 2027. Choose yours in Settings."
- No change for any other zone. Windows suite (307 on main) and JS suite (26 on main) stay green.

## Review Focus

1. **The last day of a month and of the year.** On 31 Dec 2026 Notch fetches January 2027 for a district: it must come from the bundle. On 31 Dec 2027 it fetches January 2028: it must fall back to the old zone, not show nothing. Test in Task 2.
2. **The 1st of a Hijri month in the PDF.** That row has a month name (e.g. "SYA'BAN") in place of the Hijri day number. The parser must not drop or shift that day. Check in Task 1 (365 days per district).
3. **Switching zone mid-month.** A switch from SGR01 to SGRD03 must not reuse SGR01's cached file. Cache files are per zone already, so a test pins it in Task 2.
4. **The old-zone note before 2027.** In December 2026 a user on SGR01 must not see the note yet. Test in Task 3.
5. **Weather for a district.** Weather looks up the zone's place name; "Petaling" must still give a town. Check by eye in Task 3.

---

### Task 1: District data from the official PDFs

**Files:**
- Create: `tools/selangor_districts.py`, `src-tauri/data/selangor-2027.txt`

**Interfaces:**
- Produces: `src-tauri/data/selangor-2027.txt`, one line per district per day: `SGRD03 2027-01-01 06:04 13:19 16:42 19:16 20:31` (code, date, Subuh, Zohor, Asar, Maghrib, Isyak, 24-hour). Sorted by code, then date. 3285 lines.

- [ ] **Step 1:** Write the script. Arguments: the folder holding the nine PDFs, an optional folder holding the cross-check JSON files (`SGRD0n.json`, `period=year` JAKIM shape), and the output path. Read each PDF page with pypdf. Day rows start with a weekday (`AHAD|ISNIN|SELASA|RABU|KHAMIS|JUMAAT|SABTU`) followed by the Gregorian day. The Hijri column is a number or a month name, then seven times (Imsak, Subuh, Syuruq, Zohor, Asar, Maghrib, Isyak); keep Subuh, Zohor, Asar, Maghrib, Isyak, zero-padded. The month comes from the page's "BULAN <MALAY MONTH>". Map PDF files to codes by district name in the file name.
- [ ] **Step 2: Checks in the script** (exit 1 on any failure): every code has 365 dates covering 2027-01-01..2027-12-31; within each day Subuh < Zohor < Asar < Maghrib < Isyak; every time is HH:MM. When the cross-check folder is given: print every (code, date, prayer, PDF, copy) that differs, and the count.
- [ ] **Step 3: Run it.** Download the cross-check files from `https://cdn.jsdelivr.net/gh/waktu-solat/malaysia@main/SGRD0n/2027.json` into the scratchpad. Run `scratchpad/venv/bin/python -I tools/selangor_districts.py <pdfs> <copy> src-tauri/data/selangor-2027.txt`. Expected: checks pass and 0 differences. For any differences, check those rows in the PDF by eye (Read tool) and ledger them; the PDF wins.
- [ ] **Step 4: Spot check by eye:** Petaling 1 January (06:04 13:19 16:42 19:16 20:31, from the PDF read on 2026-12-14) and one mid-year row per district.
- [ ] **Step 5: Commit**: "Add the official 2027 Selangor district prayer times".

### Task 2: Serve a district's month from the bundle

**Files:**
- Modify: `src-tauri/src/prayer.rs`, `src-tauri/src/prayer_zones.rs`
- Test: `mod tests` in both

**Interfaces:**
- Consumes: `data/selangor-2027.txt` (Task 1), via `include_str!`.
- Produces: `pub fn bundled_month(zone: &str, month: (i32, u32)) -> Option<String>` in prayer.rs: JAKIM-shaped JSON (`{"status":"OK!","prayerTime":[{"date":"01-Jan-2027","fajr":"06:04:00","dhuhr":…,"asr":…,"maghrib":…,"isha":…}]}`) for a district month in the data, else None.
- Produces: `pub fn old_zone(zone: &str) -> Option<&'static str>` in prayer_zones.rs (district → SGR01/02/03, per Global Constraints).
- `fetch_month` first returns `bundled_month(zone, month)` when Some. For a district month not in the bundle, it fetches e-solat with `old_zone(zone)`. Other zones are unchanged.
- ZONES gains the nine `(code, name)` entries after SGR03, names exactly as in Global Constraints.

- [ ] **Step 1: Failing tests:**

```rust
#[test]
fn district_month_comes_from_the_bundle() {
    let days = parse_month(&bundled_month("SGRD03", (2027, 1)).unwrap()).unwrap();
    assert_eq!(days.len(), 31);
    assert_eq!(days[0].date, NaiveDate::from_ymd_opt(2027, 1, 1).unwrap());
    assert_eq!(days[0].times[0], kl(2027, 1, 1, 6, 4)); // Subuh 06:04
    assert_eq!(days[0].times[4], kl(2027, 1, 1, 20, 31)); // Isyak 20:31
}
#[test]
fn outside_the_bundle_is_none() {
    assert!(bundled_month("SGRD03", (2026, 12)).is_none());
    assert!(bundled_month("SGRD03", (2028, 1)).is_none());
    assert!(bundled_month("SGR01", (2027, 1)).is_none());
}
#[test]
fn district_falls_back_to_its_old_zone() {
    // a Runner fake that records the URL: SGRD08 in Dec 2026 asks e-solat for SGR03
}
```
plus `old_zone` tests (`SGRD05` → `SGR01`, `SGRD06` → `SGR02`, `SGRD09` → `SGR03`, `WLY01` → None) and `nine_districts_listed_after_sgr03`. Use the file's existing time helper for `kl(...)`, or add one in tests.

- [ ] **Step 2:** Windows `cargo test prayer` → fails (functions not defined).
- [ ] **Step 3:** Implement `bundled_month`, `old_zone`, the `fetch_month` branch and the ZONES entries.
- [ ] **Step 4:** Windows `cargo test` → all pass (307 + new).
- [ ] **Step 5: Commit**: "Use the official district times for Selangor districts from 2027".

### Task 3: Old-zone note on the Prayer page

**Files:**
- Modify: `src-tauri/src/view.rs` (`PrayerView.note: Option<String>`, `prayer_view(days, now, place, zone)`), `src-tauri/src/app_state.rs` (pass the zone), `src/notch.js` + `src/index.html` (show the note under the title)
- Test: view.rs tests

**Interfaces:**
- `prayer_view` gains `zone: &str`. `note` is Some(the exact Global Constraints text) when the zone is SGR01, SGR02 or SGR03 and the Malaysia date is 2027-01-01 or later; otherwise None.

- [ ] **Step 1: Failing tests:** `old_zone_note_from_2027` (SGR01 at 2027-01-01 08:00 MYT → Some(text)); `no_note_in_2026_or_for_districts` (SGR01 at 2026-12-31 23:59 MYT → None; SGRD03 in 2027 → None; WLY01 → None). Existing `prayer_view` calls get `"WLY01"`.
- [ ] **Step 2:** Windows `cargo test view` → fails.
- [ ] **Step 3:** Implement. In the page, add `<p class="prayer__note" id="prayer-note" hidden></p>` under the title; notch.js sets `textContent` and `hidden = !p.note`. It uses the existing muted text style (no new colours).
- [ ] **Step 4:** Windows `cargo test` and `node --test tests/*.test.js` → all pass.
- [ ] **Step 5: Check by eye** in a Windows release build: Settings shows the nine districts under Selangor. With SGRD03 chosen, the Prayer page shows "Prayer · Petaling", today's December times (from SGR01, the fallback) and the weather town.
- [ ] **Step 6: Commit**: "Tell Selangor users on an old zone to choose their district in 2027".

### Task 4: Docs and release 1.13.4

**Files:**
- Modify: `docs/GUIDE.md` (prayer zones: Selangor districts from 2027, and the yearly data note), `docs/MAINTAINING.md` (yearly step: regenerate `selangor-2027.txt` for the next year with the tool until JAKIM has the districts), version in `tauri.conf.json`, `Cargo.toml`, `Cargo.lock`

- [ ] **Step 1:** Docs as above. Commit: "Document Selangor districts and their yearly data".
- [ ] **Step 2:** Code review and security audit of the branch (session rules), then fix findings.
- [ ] **Step 3: Release, after the owner's OK** (it publishes): merge to main, bump to 1.13.4, build and sign the Windows installer and the Docker .deb, and create the GitHub release with the four assets. Verify both signatures from GitHub.
