#!/usr/bin/env python3
"""Tests of calendar-sync.py."""

import datetime as dt
import importlib.util
import json
import os
import tempfile
import unittest
import urllib.request
from pathlib import Path
from zoneinfo import ZoneInfo

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts/calendar-sync.py"


def load_module():
    spec = importlib.util.spec_from_file_location("gcal_sync", SCRIPT)
    if spec is None or spec.loader is None:
        raise ImportError(f"Cannot load {SCRIPT}")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class TestGcalSync(unittest.TestCase):
    def setUp(self):
        self.mod = load_module()
        self.tz = ZoneInfo("Asia/Ho_Chi_Minh")
        self.win_start = dt.date(2026, 12, 1)
        self.win_end = dt.date(2027, 1, 31)

    def days(self, *lines, extra=()):
        ics = "\r\n".join(["BEGIN:VEVENT", "UID:a", "SUMMARY:X", *lines, "END:VEVENT", *extra])
        return [(e["date"], e["time"]) for e in self.mod.parse_ics(ics, window_start=self.win_start, window_end=self.win_end, local_tz=self.tz)]

    def test_a_redirect_never_leaves_https(self):
        opener = self.mod._opener()
        handlers = [h for h in opener.handlers if isinstance(h, urllib.request.HTTPRedirectHandler)]
        self.assertEqual(len(handlers), 1)
        req = urllib.request.Request("https://calendar.example/a.ics")
        go = lambda url: handlers[0].redirect_request(req, None, 302, "Found", {}, url)
        self.assertEqual(go("https://other.example/a.ics").full_url, "https://other.example/a.ics")
        with self.assertRaises(ValueError):
            go("http://calendar.example/a.ics")

    def test_a_moved_day_of_a_series_shows_once(self):
        moved = ["BEGIN:VEVENT", "UID:a", "SUMMARY:X", "RECURRENCE-ID;TZID=Asia/Ho_Chi_Minh:20261209T090000", "DTSTART;TZID=Asia/Ho_Chi_Minh:20261210T140000", "END:VEVENT"]
        got = self.days("DTSTART;TZID=Asia/Ho_Chi_Minh:20261202T090000", "RRULE:FREQ=WEEKLY;COUNT=3", extra=moved)
        self.assertEqual(got, [("2026-12-02", "09:00"), ("2026-12-10", "14:00"), ("2026-12-16", "09:00")])

    def test_an_entry_of_several_days_is_on_each_of_them(self):
        self.assertEqual([d for d, _ in self.days("DTSTART;VALUE=DATE:20261230", "DTEND;VALUE=DATE:20270102")], ["2026-12-30", "2026-12-31", "2027-01-01"])

    def test_it_already_runs_when_the_window_starts(self):
        self.assertEqual([d for d, _ in self.days("DTSTART;VALUE=DATE:20261129", "DTEND;VALUE=DATE:20261203")], ["2026-12-01", "2026-12-02"])

    def test_the_second_tuesday_and_the_last_friday(self):
        self.assertEqual([d for d, _ in self.days("DTSTART;VALUE=DATE:20261110", "RRULE:FREQ=MONTHLY;BYDAY=2TU")], ["2026-12-08", "2027-01-12"])
        self.assertEqual([d for d, _ in self.days("DTSTART;VALUE=DATE:20261127", "RRULE:FREQ=MONTHLY;BYDAY=-1FR")], ["2026-12-25", "2027-01-29"])

    def test_the_31st_only_where_there_is_one(self):
        self.assertEqual([d for d, _ in self.days("DTSTART;VALUE=DATE:20261031", "RRULE:FREQ=MONTHLY")], ["2026-12-31", "2027-01-31"])

    def test_an_old_daily_entry_still_comes(self):
        self.assertEqual(len(self.days("DTSTART;VALUE=DATE:20100101", "RRULE:FREQ=DAILY")), 62)

    def test_parse_all_day_and_timed_utc_events(self):
        ics = "\r\n".join([
            "BEGIN:VCALENDAR",
            "VERSION:2.0",
            "BEGIN:VEVENT",
            "UID:evt-all-day@google.com",
            "DTSTART;VALUE=DATE:20261224",
            "SUMMARY:Christmas Eve\\, family",
            "DESCRIPTION:Dinner\\nat home",
            "END:VEVENT",
            "BEGIN:VEVENT",
            "UID:evt-utc@google.com",
            "DTSTART:20261225T023000Z",
            "SUMMARY:Morning Standup",
            "LOCATION:Room 101",
            "DESCRIPTION:Weekly check-in",
            "END:VEVENT",
            "END:VCALENDAR",
        ])
        events = self.mod.parse_ics(
            ics,
            color=2,
            calendar_name="Main",
            window_start=self.win_start,
            window_end=self.win_end,
            local_tz=self.tz,
        )
        self.assertEqual(len(events), 2)

        all_day = events[0]
        self.assertEqual(all_day["date"], "2026-12-24")
        self.assertEqual(all_day["time"], "")
        self.assertEqual(all_day["title"], "Christmas Eve, family")
        self.assertEqual(all_day["note"], "Dinner at home")
        self.assertEqual(all_day["color"], 2)
        self.assertEqual(all_day["kind"], "event")
        self.assertFalse(all_day["done"])
        self.assertEqual(all_day["source"], "gcal")
        self.assertTrue(all_day["id"].startswith("gcal:"))

        timed = events[1]
        # 02:30 UTC == 09:30 Asia/Ho_Chi_Minh (UTC+7)
        self.assertEqual(timed["date"], "2026-12-25")
        self.assertEqual(timed["time"], "09:30")
        self.assertEqual(timed["title"], "Morning Standup")
        self.assertEqual(timed["note"], "Room 101 · Weekly check-in")

    def test_parse_tzid_folded_lines_and_skip_cancelled(self):
        ics = "\r\n".join([
            "BEGIN:VCALENDAR",
            "BEGIN:VEVENT",
            "UID:folded-1@google.com",
            "DTSTART;TZID=Asia/Ho_Chi_Minh:20261226T140000",
            "SUMMARY:Very Long Meeting Title About",
            "  Architecture Design",
            "END:VEVENT",
            "BEGIN:VEVENT",
            "UID:cancelled-1@google.com",
            "STATUS:CANCELLED",
            "DTSTART;VALUE=DATE:20261227",
            "SUMMARY:Should Be Ignored",
            "END:VEVENT",
            "END:VCALENDAR",
        ])
        events = self.mod.parse_ics(
            ics,
            window_start=self.win_start,
            window_end=self.win_end,
            local_tz=self.tz,
        )
        self.assertEqual(len(events), 1)
        self.assertEqual(events[0]["title"], "Very Long Meeting Title About Architecture Design")
        self.assertEqual(events[0]["date"], "2026-12-26")
        self.assertEqual(events[0]["time"], "14:00")

    def test_parse_weekly_rrule_with_exdate(self):
        ics = "\r\n".join([
            "BEGIN:VCALENDAR",
            "BEGIN:VEVENT",
            "UID:recur-1@google.com",
            "DTSTART;TZID=Asia/Ho_Chi_Minh:20261207T080000",
            "RRULE:FREQ=WEEKLY;BYDAY=MO,WE;COUNT=5",
            "EXDATE;TZID=Asia/Ho_Chi_Minh:20261209T080000",
            "SUMMARY:Japanese Class",
            "END:VEVENT",
            "END:VCALENDAR",
        ])
        events = self.mod.parse_ics(
            ics,
            window_start=self.win_start,
            window_end=self.win_end,
            local_tz=self.tz,
        )
        dates = [e["date"] for e in events]
        # Dec 7 (Mon), Dec 9 (Wed excluded), Dec 14 (Mon), Dec 16 (Wed), Dec 21 (Mon)
        self.assertEqual(dates, ["2026-12-07", "2026-12-14", "2026-12-16", "2026-12-21"])
        self.assertTrue(all(e["time"] == "08:00" for e in events))

    def test_truncates_title_and_note_to_eventmath_limits(self):
        long_title = "A" * 120
        long_desc = "B" * 300
        ics = "\r\n".join([
            "BEGIN:VCALENDAR",
            "BEGIN:VEVENT",
            "UID:long-1@google.com",
            "DTSTART;VALUE=DATE:20261228",
            f"SUMMARY:{long_title}",
            f"DESCRIPTION:{long_desc}",
            "END:VEVENT",
            "END:VCALENDAR",
        ])
        events = self.mod.parse_ics(
            ics,
            window_start=self.win_start,
            window_end=self.win_end,
            local_tz=self.tz,
        )
        self.assertEqual(len(events[0]["title"]), 80)
        self.assertEqual(len(events[0]["note"]), 240)

    def test_strips_raw_urls_from_note(self):
        ics = "\r\n".join([
            "BEGIN:VCALENDAR",
            "BEGIN:VEVENT",
            "UID:url-1@google.com",
            "DTSTART;TZID=Asia/Ho_Chi_Minh:20261224T140000",
            "SUMMARY:Review",
            "LOCATION:Room A",
            "DESCRIPTION:ontap-plan. https://example.com/plan?a=1&b=2",
            "END:VEVENT",
            "BEGIN:VEVENT",
            "UID:url-only@google.com",
            "DTSTART;TZID=Asia/Ho_Chi_Minh:20261224T160000",
            "SUMMARY:Online Meet",
            "DESCRIPTION:https://meet.google.com/abc-defg-hij",
            "END:VEVENT",
            "END:VCALENDAR",
        ])
        events = self.mod.parse_ics(
            ics,
            window_start=self.win_start,
            window_end=self.win_end,
            local_tz=self.tz,
        )
        self.assertEqual(events[0]["note"], "Room A · ontap-plan.")
        self.assertEqual(events[1]["note"], "")

    def test_sync_rejects_non_https_and_preserves_cache_on_error(self):
        with tempfile.TemporaryDirectory() as tmp:
            cfg = Path(tmp) / "gcal.json"
            cache = Path(tmp) / "gcal-events.json"
            existing = {"updatedAt": "2026-12-23T00:00:00+07:00", "events": [{"id": "gcal:old", "title": "Old", "date": "2026-12-24", "time": "", "note": "", "color": 0, "kind": "event", "done": False, "source": "gcal"}]}
            cache.write_text(json.dumps(existing), encoding="utf-8")
            cfg.write_text(json.dumps({"calendars": [{"name": "Bad", "url": "http://example.com/bad.ics", "color": 0}]}), encoding="utf-8")

            rc = self.mod.sync(config_path=cfg, cache_path=cache)
            self.assertNotEqual(rc, 0)
            after = json.loads(cache.read_text(encoding="utf-8"))
            self.assertEqual(after["events"], existing["events"])

    def test_sync_missing_config_exits_zero_without_error(self):
        with tempfile.TemporaryDirectory() as tmp:
            cfg = Path(tmp) / "missing.json"
            cache = Path(tmp) / "gcal-events.json"
            rc = self.mod.sync(config_path=cfg, cache_path=cache)
            self.assertEqual(rc, 0)
            self.assertFalse(cache.exists())


if __name__ == "__main__":
    unittest.main()
