# Selangor prayer times by district (2027)

Date: 2026-12-14. Branch: `feature/selangor-districts`. Approved by the owner in conversation.

## Why

From 1 January 2027 Selangor sets prayer times for each of its 9 districts instead of 3 zones
(Jabatan Mufti Negeri Selangor, notice of 27 Nov 2026). Notch reads JAKIM e-solat, which still
has only SGR01–SGR03 and has given no date for the districts. Without a change, Selangor users
(the owner is on SGR01) get the old zone's times, a few minutes off in some districts.

## Approaches considered

1. **Built into Notch (picked by the owner).** The official 2027 district times ship inside the
   app. Works offline and does not wait for JAKIM; needs a release before 1 January and new data
   each year until JAKIM has the districts.
2. Read the unofficial waktu-solat/malaysia GitHub copy at run time: less work, but not official
   and could change or vanish.
3. Wait for JAKIM: no work, but wrong times until JAKIM adds the districts.

## Design

- **Zones.** Nine new codes in the zone list, after SGR03, in the Mufti's order: SGRD01 Hulu
  Selangor, SGRD02 Gombak, SGRD03 Petaling, SGRD04 Hulu Langat, SGRD05 Sepang, SGRD06 Sabak
  Bernam, SGRD07 Kuala Selangor, SGRD08 Klang, SGRD09 Kuala Langat (the same codes as the
  waktu-solat/malaysia project; Notch's own, so a later JAKIM code cannot clash). Old SGR01–03 stay.
- **Data.** `tools/selangor_districts.py` reads the nine official PDFs
  (muftiselangor.gov.my/takwim-solat) and writes `src-tauri/data/selangor-2027.txt`, one line per
  district per day with Subuh, Zohor, Asar, Maghrib, Isyak. The script checks 365 days per
  district and times in order within each day, and compares every time with the
  waktu-solat/malaysia copy, listing differences. The official PDF wins.
- **Supply.** For a district code, `fetch_month` returns the bundled month in JAKIM's JSON shape,
  so saving, reading and alerts stay as they are. A month the data does not cover (December 2026,
  2028 on) comes from e-solat with the district's old zone (Petaling → SGR01 and so on).
- **Old-zone note.** From 1 January 2027, a user still on SGR01–03 sees one line on the Prayer
  page: "Selangor uses districts from 2027. Choose yours in Settings." Notch never switches the
  zone itself (SGR01 covers five districts).
- **Release.** 1.13.4 before 31 December: Windows installer and Ubuntu package (Docker build).
  The Mac branch picks it up when merged.

## Non-goals

- No automatic district choice, no map or location lookup.
- No 2028 data now; next year needs the Mufti's 2028 timetable unless JAKIM has the districts.
- Imsak and Syuruq are not stored (Notch shows only the five prayers).

## Left to the builder

- Line format of the data file and the exact wording of the Settings labels.
