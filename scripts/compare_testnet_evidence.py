#!/usr/bin/env python3
"""Check two completed ARETOVUS physical-host logs; never attest hardware identity."""
from __future__ import annotations

import argparse
import json
import re
import tempfile
from datetime import datetime, timedelta, timezone
from pathlib import Path


def latest_run(path: Path) -> tuple[dict, list[dict], dict]:
    current: tuple[dict, list[dict], dict] | None = None
    with path.open(encoding="utf-8") as source:
        for raw in source:
            if not raw.strip():
                continue
            event = json.loads(raw)
            if not isinstance(event, dict):
                raise ValueError(f"{path}: expected a JSON object")
            kind = event.get("event")
            if kind == "start":
                current = (event, [], {})
            elif kind == "sample" and current is not None and not current[2]:
                current[1].append(event)
            elif kind == "finish" and current is not None and not current[2]:
                current[2].update(event)
            else:
                raise ValueError(f"{path}: invalid event order or unknown event")
    if current is None or not current[2]:
        raise ValueError(f"{path}: latest run has no completion marker")
    return current


def validate_single(path: Path, minimum_hours: int) -> tuple[str, str, int, str, datetime, datetime]:
    start, samples, finish = latest_run(path)
    label = start.get("host_label")
    if not isinstance(label, str) or not re.fullmatch(r"[a-zA-Z0-9_.-]{1,64}", label):
        raise ValueError(f"{path}: invalid host label")
    if finish.get("host_label") != label:
        raise ValueError(f"{label}: finish belongs to another host")
    commit = start.get("commit")
    digest = start.get("binary_sha256")
    if not isinstance(commit, str) or not re.fullmatch(r"[a-fA-F0-9]{40}", commit):
        raise ValueError(f"{label}: a real 40-character Git SHA is required")
    if not isinstance(digest, str) or not re.fullmatch(r"[a-fA-F0-9]{64}", digest):
        raise ValueError(f"{label}: missing or malformed binary checksum")

    def seconds(value: object) -> float:
        if type(value) not in (int, float) or not 0 <= value < float("inf"):
            raise ValueError(f"{label}: invalid duration")
        return value

    required = minimum_hours * 3600
    requested = seconds(start.get("duration_required_seconds"))
    elapsed = seconds(finish.get("elapsed_seconds"))
    # The producer rounds monotonic measurements to milliseconds.
    if not required <= requested <= 168 * 3600 or elapsed + 0.0005 < requested:
        raise ValueError(f"{label}: requested duration not completed")
    for field in ("local_probe_passed", "duration_reached", "binary_unchanged", "counts_as_4h"):
        if finish.get(field) is not True:
            raise ValueError(f"{label}: missing confirmation for {field}")
    if finish.get("counts_as_72h") is not (requested >= 72 * 3600):
        raise ValueError(f"{label}: inconsistent 72h classification")
    for field in ("errors", "samples", "distinct_heights", "last_height"):
        if type(finish.get(field)) is not int:
            raise ValueError(f"{label}: invalid {field}")
    if finish["errors"] != 0 or len(samples) != finish["samples"] or len(samples) < 2:
        raise ValueError(f"{label}: errors or sample count mismatch")
    previous = 0.0
    heights = set()
    for sample in samples:
        height, tip = sample.get("height"), sample.get("tip")
        if sample.get("status") != "ok" or sample.get("host_label") != label:
            raise ValueError(f"{label}: invalid sample")
        if type(height) is not int or height < 0:
            raise ValueError(f"{label}: invalid sample height")
        if not isinstance(tip, str) or not re.fullmatch(r"[a-f0-9]{64}", tip):
            raise ValueError(f"{label}: invalid sample tip")
        current = seconds(sample.get("elapsed_seconds"))
        if not previous <= current <= elapsed:
            raise ValueError(f"{label}: inconsistent sample time")
        previous = current
        heights.add(height)
    final = samples[-1]
    # A probe starting before the deadline can finish after it. Include the
    # last verification, but never silently credit an unsampled tail.
    covered = previous + seconds(final.get("verify_seconds", 0))
    # The producer flushes the sample before checking its deadline. Permit
    # one second for that write, matching the resolution of the UTC records.
    if covered + 1.0 < requested or covered > elapsed + 0.001:
        raise ValueError(f"{label}: last verification does not cover the requested window")
    if final["height"] != finish["last_height"] or final["tip"] != finish.get("last_tip"):
        raise ValueError(f"{label}: inconsistent final tip")
    if len(heights) < 2 or len(heights) != finish["distinct_heights"]:
        raise ValueError(f"{label}: inconsistent block progression")
    if not all(isinstance(event.get("utc"), str) for event in (start, finish)):
        raise ValueError(f"{label}: missing UTC timestamp")
    start_time = datetime.fromisoformat(start["utc"])
    finish_time = datetime.fromisoformat(finish["utc"])
    if start_time.tzinfo is None or finish_time.tzinfo is None:
        raise ValueError(f"{label}: UTC timestamps must include timezone")
    # Tolerate at most 30 minutes of wall-clock adjustments. This check is
    # supplementary to monotonic elapsed time recorded by the probe.
    if abs((finish_time - start_time).total_seconds() - elapsed) > 1800:
        raise ValueError(f"{label}: UTC and elapsed duration disagree")
    return label, commit, final["height"], final["tip"], start_time, finish_time


def compare(left: Path, right: Path, minimum_hours: int = 4) -> tuple[int, str]:
    if minimum_hours not in (4, 72):
        raise ValueError("minimum_hours must be 4 or 72")
    a, b = validate_single(left, minimum_hours), validate_single(right, minimum_hours)
    if a[0] == b[0]:
        raise ValueError("host labels must differ")
    if a[1] != b[1]:
        raise ValueError("hosts ran different ARETOVUS commits")
    if a[2:4] != b[2:4]:
        raise ValueError("host height or tip differs; stop mining and resync")
    overlap = (min(a[5], b[5]) - max(a[4], b[4])).total_seconds()
    if overlap < minimum_hours * 3600 * 0.75:
        raise ValueError("two host observation windows do not sufficiently overlap")
    return a[2], a[3]


def self_test() -> None:
    # Synthetic fixtures test only the parser and gate logic; never count as
    # evidence of physical uptime, network resilience, or 4h of testing.
    def fixture(label: str, hours: int, tip: str, start_offset_hours: int = 0) -> str:
        begin = datetime(2026, 10, 31, tzinfo=timezone.utc) + timedelta(hours=start_offset_hours)
        end = begin + timedelta(hours=hours)
        common = {"host_label": label}
        events = [
            {**common, "event": "start", "utc": begin.isoformat(), "commit": "a" * 40,
             "binary_sha256": "b" * 64, "duration_required_seconds": hours * 3600},
            {**common, "event": "sample", "utc": begin.isoformat(), "status": "ok",
             "height": 1, "tip": "c" * 64, "elapsed_seconds": 0},
            {**common, "event": "sample", "utc": end.isoformat(), "status": "ok",
             "height": 2, "tip": tip, "elapsed_seconds": hours * 3600},
            {**common, "event": "finish", "utc": end.isoformat(),
             "local_probe_passed": True, "duration_reached": True,
             "counts_as_4h": hours >= 4, "counts_as_72h": hours >= 72,
             "elapsed_seconds": hours * 3600, "errors": 0,
             "binary_unchanged": True, "samples": 2, "distinct_heights": 2,
             "last_height": 2, "last_tip": tip},
        ]
        return "\n".join(json.dumps(e) for e in events) + "\n"

    with tempfile.TemporaryDirectory(prefix="aretovus-evidence-selftest-") as d:
        left, right = Path(d, "a.jsonl"), Path(d, "b.jsonl")
        left.write_text(fixture("pc-a", 4, "d" * 64), encoding="utf-8")
        right.write_text(fixture("pc-b", 4, "d" * 64), encoding="utf-8")
        assert compare(left, right, 4) == (2, "d" * 64)
        try:
            compare(left, right, 72)
        except ValueError:
            pass
        else:
            raise AssertionError("4h test improperly accepted as 72h")
        right.write_text(fixture("pc-b", 4, "e" * 64), encoding="utf-8")
        try:
            compare(left, right)
        except ValueError:
            pass
        else:
            raise AssertionError("mismatched tips accepted")
        right.write_text(fixture("pc-b", 4, "d" * 64, start_offset_hours=8), encoding="utf-8")
        try:
            compare(left, right)
        except ValueError:
            pass
        else:
            raise AssertionError("nonoverlapping windows accepted")
        left.write_text(fixture("pc-a", 72, "d" * 64), encoding="utf-8")
        right.write_text(fixture("pc-b", 72, "d" * 64), encoding="utf-8")
        assert compare(left, right, 72) == (2, "d" * 64)
        # Each pair below would otherwise agree on the same final state.
        def reject_change(index: int, changes: dict) -> None:
            for path, label in ((left, "pc-a"), (right, "pc-b")):
                events = [json.loads(line) for line in fixture(label, 4, "d" * 64).splitlines()]
                events[index].update(changes)
                path.write_text("".join(json.dumps(e) + "\n" for e in events), encoding="utf-8")
            try:
                compare(left, right, 4)
            except ValueError:
                return
            raise AssertionError(f"invalid evidence accepted at {index}: {changes}")

        for index, changes in [
            (-1, {"duration_reached": "false"}),
            (-1, {"local_probe_passed": 1}),
            (-1, {"binary_unchanged": "false"}),
            (-1, {"counts_as_4h": "true"}),
            (-1, {"counts_as_72h": True}),
            (-1, {"elapsed_seconds": float("nan")}),
            (0, {"duration_required_seconds": 72 * 3600}),
            (-1, {"errors": False}),
            (-1, {"distinct_heights": 3}),
            (-1, {"host_label": "unrelated"}),
            (0, {"utc": None}),
            (1, {"elapsed_seconds": -1}),
            (2, {"elapsed_seconds": 15000}),
            (2, {"elapsed_seconds": 1}),
            (2, {"elapsed_seconds": 14398}),
            (2, {"verify_seconds": 10}),
            (1, {"height": True}),
            (1, {"tip": "invalid"}),
            (1, {"height": -1}),
        ]:
            reject_change(index, changes)
        # A fractional-hour request and a final probe straddling its deadline.
        for path, label in ((left, "pc-a"), (right, "pc-b")):
            events = [json.loads(line) for line in fixture(label, 4, "d" * 64).splitlines()]
            events[0]["duration_required_seconds"] = 14400.0004
            events[2].update(elapsed_seconds=14399.8, verify_seconds=0.19)
            path.write_text("".join(json.dumps(e) + "\n" for e in events), encoding="utf-8")
        assert compare(left, right, 4) == (2, "d" * 64)
    print("synthetic 4h/72h gates, overlap, timing, types and sample consistency passed")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--left", type=Path)
    parser.add_argument("--right", type=Path)
    parser.add_argument("--minimum-hours", type=int, choices=(4, 72), default=4)
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return 0
    if args.left is None or args.right is None:
        parser.error("--left and --right required")
    height, tip = compare(args.left, args.right, args.minimum_hours)
    print(f"Local {args.minimum_hours}h evidence format checks passed; "
          f"both host logs report height={height} tip={tip}")
    print("Operator must still verify independent physical PCs and genuine logs.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
