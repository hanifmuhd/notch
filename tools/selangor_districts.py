"""Turns the Selangor Mufti's 2027 district timetables (PDF) into Notch's data file.

Run once a year until JAKIM e-solat has the districts:
    python -I tools/selangor_districts.py <pdf folder> [<cross-check folder>] <out file>
Then add the out file's lines to src-tauri/data/selangor-districts.txt (keep last year's until it ends).

PDFs: https://www.muftiselangor.gov.my/takwim-solat/ (one per district). The optional
cross-check folder holds SGRD0n.json from github.com/waktu-solat/malaysia; differences are
listed, and the official PDF wins. Needs pypdf (use a throwaway venv). Exits 1 on any problem.
Output line: `SGRD03 2027-01-01 06:04 13:19 16:42 19:16 20:31` (Subuh Zohor Asar Maghrib Isyak).
"""
import datetime
import json
import pathlib
import re
import sys

import pypdf

YEAR = 2027
# Notch's codes, in the Mufti's order; the PDF file names contain these district names.
DISTRICTS = [
    ("SGRD01", "HULU-SELANGOR"), ("SGRD02", "GOMBAK"), ("SGRD03", "PETALING"),
    ("SGRD04", "HULU-LANGAT"), ("SGRD05", "SEPANG"), ("SGRD06", "SABAK-BERNAM"),
    ("SGRD07", "KUALA-SELANGOR"), ("SGRD08", "KLANG"), ("SGRD09", "KUALA-LANGAT"),
]
MONTHS = ["JANUARI", "FEBRUARI", "MAC", "APRIL", "MEI", "JUN", "JULAI", "OGOS",
          "SEPTEMBER", "OKTOBER", "NOVEMBER", "DISEMBER"]
COPY_MONTHS = {m: i + 1 for i, names in enumerate([("jan",), ("feb",), ("mar", "mac"), ("apr",), ("may", "mei"),
    ("jun",), ("jul",), ("aug", "ogos"), ("sep",), ("oct", "okt"), ("nov",), ("dec", "dis")]) for m in names}
DAY_ROW = re.compile(r"^(AHAD|ISNIN|SELASA|RABU|KHAMIS|JUMAAT|SABTU)\s+(\d{1,2})\s+.+?((?:\s+\d{1,2}:\d{2}){7})\s*$")  # Hijri day, or a month name of 1-2 words


def hm(t):
    h, m = t.split(":")
    return f"{int(h):02d}:{m}"


def read_pdf(path):
    """{date: (subuh, zohor, asar, maghrib, isyak)} from one district's PDF."""
    days = {}
    for page in pypdf.PdfReader(str(path)).pages:
        lines = page.extract_text().splitlines()
        head = lines[0].split()
        month = MONTHS.index(head[1]) + 1  # "HARI <MONTH> <HIJRI MONTH> IMSAK ..."
        for line in lines[1:]:
            m = DAY_ROW.match(line.strip())
            if not m:
                continue
            t = m.group(3).split()  # imsak subuh syuruq zohor asar maghrib isyak
            date = datetime.date(YEAR, month, int(m.group(2)))
            if date in days:
                raise SystemExit(f"{path.name}: {date} twice")
            days[date] = tuple(hm(x) for x in (t[1], t[3], t[4], t[5], t[6]))
    return days


def main(argv):
    if len(argv) not in (3, 4):
        raise SystemExit(__doc__)
    pdfs, out = pathlib.Path(argv[1]), pathlib.Path(argv[-1])
    copy = pathlib.Path(argv[2]) if len(argv) == 4 else None
    first = datetime.date(YEAR, 1, 1)
    year = [first + datetime.timedelta(n) for n in range((datetime.date(YEAR + 1, 1, 1) - first).days)]
    problems, lines, diffs = [], [], 0
    for code, name in DISTRICTS:
        files = [p for p in pdfs.glob("*.pdf") if p.name.upper().startswith(name + "-") or p.stem.upper() == name]
        if len(files) != 1:
            problems.append(f"{code}: expected one PDF named {name}, found {[f.name for f in files]}")
            continue
        days = read_pdf(files[0])
        missing = [d for d in year if d not in days]
        if missing or len(days) != len(year):
            problems.append(f"{code}: {len(days)} days, missing {missing[:5]}")
        for d, t in sorted(days.items()):
            if list(t) != sorted(t) or len(set(t)) != 5:
                problems.append(f"{code} {d}: times out of order {t}")
            lines.append(f"{code} {d.isoformat()} {' '.join(t)}")
        if copy:
            rows = json.loads((copy / f"{code}.json").read_text())["prayerTime"]
            for r in rows:
                dd, mon, yy = r["date"].split("-")  # JAKIM style: English or Malay (Mac, Mei, Ogos, Okt, Dis)
                d = datetime.date(int(yy), COPY_MONTHS[mon.lower()], int(dd))
                theirs = tuple(r[k][:5] for k in ("fajr", "dhuhr", "asr", "maghrib", "isha"))
                if days.get(d) != theirs:
                    diffs += 1
                    print(f"differs {code} {d}: PDF {days.get(d)} copy {theirs}")
    print(f"{len(lines)} lines, {diffs} differences from the copy")
    if problems:
        print("\n".join(problems))
        raise SystemExit(1)
    out.write_text("\n".join(lines) + "\n")


if __name__ == "__main__":
    main(sys.argv)
