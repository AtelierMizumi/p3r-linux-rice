#!/usr/bin/env python3
"""Fetches the private .ics links of Google Calendar for the Calendar screen of the menu.

The settings and the cache are those of the Mizu rice, so both show the same days.

Config (outside the repo, chmod 600):
  ~/.config/mizu/gcal.json
  {
    "calendars": [
      {
        "name": "Main",
        "url": "https://calendar.google.com/calendar/ical/.../basic.ics",
        "color": 0
      }
    ]
  }

Cache output:
  ${XDG_CACHE_HOME:-~/.cache}/mizu/state/gcal-events.json
"""

from __future__ import annotations

import calendar
import datetime as dt
import json
import os
import re
import sys
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any
from zoneinfo import ZoneInfo

MAX_EVENTS = 1000
MAX_TITLE = 80
MAX_NOTE = 240
COLORS = 5
TIMEOUT_SECONDS = 10

WEEKDAY_MAP = {
    "MO": 0,
    "TU": 1,
    "WE": 2,
    "TH": 3,
    "FR": 4,
    "SA": 5,
    "SU": 6,
}


def default_config_path() -> Path:
    env = os.environ.get("MIZU_GCAL_CONFIG")
    if env:
        return Path(env)
    xdg = os.environ.get("XDG_CONFIG_HOME")
    base = Path(xdg) if xdg else Path.home() / ".config"
    return base / "mizu" / "gcal.json"


def default_cache_path() -> Path:
    env = os.environ.get("MIZU_GCAL_CACHE")
    if env:
        return Path(env)
    xdg = os.environ.get("XDG_CACHE_HOME")
    base = Path(xdg) if xdg else Path.home() / ".cache"
    return base / "mizu" / "state" / "gcal-events.json"


def _unfold_lines(text: str) -> list[str]:
    normalized = text.replace("\r\n", "\n").replace("\r", "\n")
    out: list[str] = []
    for line in normalized.split("\n"):
        if line.startswith((" ", "\t")) and out:
            out[-1] += line[1:]
        else:
            out.append(line)
    return out


def _unescape_ics(value: str) -> str:
    value = value.replace("\\\\", "\x00")
    value = value.replace("\\n", " ").replace("\\N", " ")
    value = value.replace("\\,", ",").replace("\\;", ";")
    value = value.replace("\x00", "\\")
    return re.sub(r"\s+", " ", value).strip()


def _strip_urls(value: str) -> str:
    cleaned = re.sub(r"https?://\S+", "", value)
    cleaned = re.sub(r"\s+", " ", cleaned).strip(" ·,-")
    return cleaned


def _parse_prop(line: str) -> tuple[str, dict[str, str], str] | None:
    if ":" not in line:
        return None
    left, value = line.split(":", 1)
    parts = left.split(";")
    name = parts[0].upper()
    params: dict[str, str] = {}
    for p in parts[1:]:
        if "=" in p:
            k, v = p.split("=", 1)
            params[k.upper()] = v.strip('"')
    return name, params, value


def _parse_dt(params: dict[str, str], value: str, local_tz: dt.tzinfo) -> tuple[dt.date, str, dt.datetime | None] | None:
    v = value.strip()
    is_date = params.get("VALUE", "").upper() == "DATE" or re.fullmatch(r"\d{8}", v) is not None
    if is_date:
        m = re.match(r"^(\d{4})(\d{2})(\d{2})", v)
        if not m:
            return None
        d = dt.date(int(m.group(1)), int(m.group(2)), int(m.group(3)))
        return d, "", None

    m = re.fullmatch(r"(\d{4})(\d{2})(\d{2})T(\d{2})(\d{2})(\d{2})(Z?)", v)
    if not m:
        return None
    year, month, day, hour, minute, second = (int(m.group(i)) for i in range(1, 7))
    is_utc = m.group(7) == "Z"
    tzid = params.get("TZID")

    if is_utc:
        aware = dt.datetime(year, month, day, hour, minute, second, tzinfo=dt.timezone.utc)
        local_dt = aware.astimezone(local_tz)
    elif tzid:
        try:
            src_tz = ZoneInfo(tzid)
            local_dt = dt.datetime(year, month, day, hour, minute, second, tzinfo=src_tz).astimezone(local_tz)
        except Exception:
            local_dt = dt.datetime(year, month, day, hour, minute, second, tzinfo=local_tz)
    else:
        local_dt = dt.datetime(year, month, day, hour, minute, second, tzinfo=local_tz)

    return local_dt.date(), f"{local_dt.hour:02d}:{local_dt.minute:02d}", local_dt


def _parse_rrule(raw: str) -> dict[str, str]:
    out: dict[str, str] = {}
    for item in raw.split(";"):
        if "=" in item:
            k, v = item.split("=", 1)
            out[k.upper()] = v.strip()
    return out


def _add_months(d: dt.date, months: int) -> dt.date:
    y = d.year + (d.month - 1 + months) // 12
    m = (d.month - 1 + months) % 12 + 1
    last_day = calendar.monthrange(y, m)[1]
    return dt.date(y, m, min(d.day, last_day))


def _nth_weekday(first: dt.date, byday: str) -> dt.date | None:
    """`2TU` is the second Tuesday of the month, `-1FR` its last Friday."""
    m = re.fullmatch(r"(-?\d)([A-Z]{2})", byday.split(",")[0])
    if not m or m.group(2) not in WEEKDAY_MAP:
        return None
    n, wd = int(m.group(1)), WEEKDAY_MAP[m.group(2)]
    days = [d for d in range(1, calendar.monthrange(first.year, first.month)[1] + 1) if dt.date(first.year, first.month, d).weekday() == wd]
    i = n - 1 if n > 0 else len(days) + n
    return first.replace(day=days[i]) if 0 <= i < len(days) else None


def _expand_dates(
    start_date: dt.date,
    rrule_raw: str | None,
    exdates: set[dt.date],
    win_start: dt.date,
    win_end: dt.date,
    local_tz: dt.tzinfo,
) -> list[dt.date]:
    if not rrule_raw:
        if win_start <= start_date <= win_end and start_date not in exdates:
            return [start_date]
        return []

    rule = _parse_rrule(rrule_raw)
    freq = rule.get("FREQ", "").upper()
    try:
        interval = max(1, int(rule.get("INTERVAL", "1")))
    except ValueError:
        interval = 1

    count_limit: int | None = None
    if "COUNT" in rule:
        try:
            count_limit = max(0, int(rule["COUNT"]))
        except ValueError:
            count_limit = None

    until_date: dt.date | None = None
    if "UNTIL" in rule:
        parsed_until = _parse_dt({}, rule["UNTIL"], local_tz)
        if parsed_until:
            until_date = parsed_until[0]

    effective_end = min(win_end, until_date) if until_date else win_end
    results: list[dt.date] = []
    seen = 0
    safety = 0

    if freq == "DAILY":
        cur = start_date
        if count_limit is None and cur < win_start:
            cur += dt.timedelta(days=(win_start - cur).days // interval * interval)
        while cur <= effective_end and safety < 2000:
            safety += 1
            seen += 1
            if cur >= win_start and cur not in exdates:
                results.append(cur)
            if count_limit is not None and seen >= count_limit:
                break
            cur += dt.timedelta(days=interval)

    elif freq == "WEEKLY":
        byday_raw = rule.get("BYDAY", "")
        weekdays = sorted({WEEKDAY_MAP[d[-2:]] for d in byday_raw.split(",") if d[-2:] in WEEKDAY_MAP})
        if not weekdays:
            weekdays = [start_date.weekday()]
        week_monday = start_date - dt.timedelta(days=start_date.weekday())
        while week_monday <= effective_end and safety < 1000:
            safety += 1
            for wd in weekdays:
                cand = week_monday + dt.timedelta(days=wd)
                if cand < start_date:
                    continue
                if cand > effective_end:
                    break
                seen += 1
                if cand >= win_start and cand not in exdates:
                    results.append(cand)
                if count_limit is not None and seen >= count_limit:
                    return results
            week_monday += dt.timedelta(weeks=interval)

    elif freq == "MONTHLY":
        idx = 0
        while safety < 500:
            safety += 1
            cand = _nth_weekday(_add_months(start_date.replace(day=1), idx * interval), rule["BYDAY"]) if "BYDAY" in rule else _add_months(start_date, idx * interval)
            if cand is None or cand < start_date or (cand.day != start_date.day and "BYDAY" not in rule):
                # A month without a fifth Friday or a 31st has no such day.
                if _add_months(start_date.replace(day=1), idx * interval) > effective_end:
                    break
                idx += 1
                continue
            if cand > effective_end:
                break
            seen += 1
            if cand >= win_start and cand not in exdates:
                results.append(cand)
            if count_limit is not None and seen >= count_limit:
                break
            idx += 1

    elif freq == "YEARLY":
        idx = 0
        while safety < 200:
            safety += 1
            try:
                cand = start_date.replace(year=start_date.year + idx * interval)
            except ValueError:
                cand = dt.date(start_date.year + idx * interval, 2, 28)
            if cand > effective_end:
                break
            seen += 1
            if cand >= win_start and cand not in exdates:
                results.append(cand)
            if count_limit is not None and seen >= count_limit:
                break
            idx += 1

    else:
        if win_start <= start_date <= win_end and start_date not in exdates:
            results.append(start_date)

    return results


def parse_ics(
    text: str,
    color: int = 0,
    calendar_name: str = "",
    calendar_idx: int = 0,
    window_start: dt.date | None = None,
    window_end: dt.date | None = None,
    local_tz: dt.tzinfo | None = None,
) -> list[dict[str, Any]]:
    tz = local_tz or dt.datetime.now().astimezone().tzinfo or dt.timezone.utc
    today = dt.datetime.now(tz).date()
    win_start = window_start or (today - dt.timedelta(days=30))
    win_end = window_end or (today + dt.timedelta(days=180))
    safe_color = color if isinstance(color, int) and 0 <= color < COLORS else 0

    lines = _unfold_lines(text)
    # A single day of a series that was moved or edited comes as an entry of its own: the series must leave it out.
    moved: dict[str, set[dt.date]] = {}
    uid, original = "", None
    for line in lines:
        prop = _parse_prop(line)
        if not prop:
            continue
        if prop[0] == "BEGIN":
            uid, original = "", None
        elif prop[0] == "UID":
            uid = prop[2].strip()
        elif prop[0] == "RECURRENCE-ID":
            original = _parse_dt(prop[1], prop[2], tz)
        elif prop[0] == "END" and uid and original:
            moved.setdefault(uid, set()).add(original[0])
    events: list[dict[str, Any]] = []
    cur: dict[str, Any] | None = None

    for line in lines:
        upper = line.strip().upper()
        if upper == "BEGIN:VEVENT":
            cur = {"exdates": set()}
            continue
        if upper == "END:VEVENT":
            if cur is None:
                continue
            ev = cur
            cur = None
            if ev.get("status", "").upper() == "CANCELLED":
                continue
            dtstart = ev.get("dtstart")
            title = ev.get("summary", "")
            if not dtstart or not title:
                continue
            start_date, time_str, _ = dtstart
            uid = ev.get("uid") or f"idx-{len(events)}"
            loc = _strip_urls(ev.get("location", ""))
            desc = _strip_urls(ev.get("description", ""))
            note_parts = [p for p in (loc, desc) if p]
            note = " · ".join(note_parts)[:MAX_NOTE]
            title_clean = title[:MAX_TITLE]
            if calendar_name and not note:
                note = ""

            # DTEND of an all-day entry is the day after its last one.
            end = ev.get("dtend")
            ev_days = 1
            if end and not time_str:
                ev_days = min(max(1, (end[0] - start_date).days), 60)
            dates = _expand_dates(
                start_date=start_date,
                rrule_raw=ev.get("rrule"),
                exdates=ev["exdates"] | (moved.get(uid, set()) if ev.get("rrule") else set()),
                win_start=win_start - dt.timedelta(days=ev_days - 1),
                win_end=win_end,
                local_tz=tz,
            )
            for occ_date in sorted({d + dt.timedelta(days=k) for d in dates for k in range(ev_days)}):
                if not win_start <= occ_date <= win_end:
                    continue
                date_key = occ_date.isoformat()
                events.append({
                    "id": f"gcal:{calendar_idx}:{uid}:{date_key}",
                    "title": title_clean,
                    "date": date_key,
                    "time": time_str,
                    "note": note,
                    "color": safe_color,
                    "kind": "event",
                    "done": False,
                    "source": "gcal",
                })
            continue
        if cur is None:
            continue

        parsed = _parse_prop(line)
        if not parsed:
            continue
        name, params, raw_val = parsed
        if name == "UID":
            cur["uid"] = raw_val.strip()
        elif name == "SUMMARY":
            cur["summary"] = _unescape_ics(raw_val)
        elif name == "DESCRIPTION":
            cur["description"] = _unescape_ics(raw_val)
        elif name == "LOCATION":
            cur["location"] = _unescape_ics(raw_val)
        elif name == "STATUS":
            cur["status"] = raw_val.strip()
        elif name == "DTSTART":
            cur["dtstart"] = _parse_dt(params, raw_val, tz)
        elif name == "DTEND":
            cur["dtend"] = _parse_dt(params, raw_val, tz)
        elif name == "RRULE":
            cur["rrule"] = raw_val.strip()
        elif name == "EXDATE":
            for piece in raw_val.split(","):
                ex = _parse_dt(params, piece, tz)
                if ex:
                    cur["exdates"].add(ex[0])

    events.sort(key=lambda e: (e["date"], e["time"] != "", e["time"], e["title"].lower(), e["id"]))
    return events[:MAX_EVENTS]


class _HttpsOnly(urllib.request.HTTPRedirectHandler):
    """The link is a secret: a redirect must not carry it over plain http."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        if not newurl.lower().startswith("https://"):
            raise ValueError("Calendar redirect must use https://")
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def _opener() -> urllib.request.OpenerDirector:
    return urllib.request.build_opener(_HttpsOnly)


def _fetch_ics(url: str) -> str:
    if not url.startswith("https://"):
        raise ValueError("Calendar URL must use https://")
    req = urllib.request.Request(url, headers={"User-Agent": "calendar-sync/1.0"})
    with _opener().open(req, timeout=TIMEOUT_SECONDS) as resp:
        raw = resp.read()
    return raw.decode("utf-8", errors="replace")


def _write_atomic(path: Path, payload: dict[str, Any]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(path.suffix + ".tmp")
    tmp.write_text(json.dumps(payload, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    os.replace(tmp, path)


def sync(config_path: Path | None = None, cache_path: Path | None = None, print_only: bool = False) -> int:
    cfg_file = config_path or default_config_path()
    out_file = cache_path or default_cache_path()

    if not cfg_file.exists():
        print(f"calendar-sync: no config at {cfg_file}; skipping", file=sys.stderr)
        return 0

    try:
        cfg = json.loads(cfg_file.read_text(encoding="utf-8"))
    except Exception as exc:
        print(f"calendar-sync: failed to read config: {exc}", file=sys.stderr)
        return 1

    calendars = cfg.get("calendars", [])
    if not isinstance(calendars, list) or not calendars:
        print("calendar-sync: no calendars configured; skipping", file=sys.stderr)
        return 0

    all_events: list[dict[str, Any]] = []
    errors = 0

    for idx, entry in enumerate(calendars):
        if isinstance(entry, str):
            url = entry.strip()
            color = idx % COLORS
            name = f"cal-{idx + 1}"
        elif isinstance(entry, dict):
            url = str(entry.get("url", "")).strip()
            color = entry.get("color", idx % COLORS)
            name = str(entry.get("name", f"cal-{idx + 1}"))
        else:
            errors += 1
            print(f"calendar-sync: invalid calendar entry at index {idx}", file=sys.stderr)
            continue

        try:
            ics_text = _fetch_ics(url)
            all_events.extend(parse_ics(ics_text, color=color, calendar_name=name, calendar_idx=idx))
        except (ValueError, urllib.error.URLError, TimeoutError, OSError) as exc:
            errors += 1
            # Never print the secret .ics URL in logs.
            print(f"calendar-sync: failed to sync '{name}': {exc}", file=sys.stderr)

    if errors == len(calendars):
        # Preserve the last good cache file on total failure.
        return 1

    all_events.sort(key=lambda e: (e["date"], e["time"] != "", e["time"], e["title"].lower(), e["id"]))
    payload = {
        "updatedAt": dt.datetime.now().astimezone().isoformat(timespec="seconds"),
        "events": all_events[:MAX_EVENTS],
    }

    if print_only:
        print(json.dumps(payload, ensure_ascii=False))
    else:
        _write_atomic(out_file, payload)
    return 0


def main(argv: list[str] | None = None) -> int:
    args = argv if argv is not None else sys.argv[1:]
    print_only = "--print" in args
    return sync(print_only=print_only)


if __name__ == "__main__":
    raise SystemExit(main())
