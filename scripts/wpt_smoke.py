#!/usr/bin/env python3
"""Run a small Web Platform Tests smoke subset under KedoJS.

The runner intentionally starts small: it adapts selected local WPT `.any.js`
files into KedoJS modules by prepending a minimal testharness-compatible
surface and the Kedo stream globals that are not global yet.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Iterable


REPO_DIR = Path(__file__).resolve().parents[1]
WORKSPACE_DIR = REPO_DIR.parent
DEFAULT_MANIFEST = REPO_DIR / "tests" / "wpt" / "smoke.json"
DEFAULT_OUT_DIR = REPO_DIR / "target" / "wpt-smoke"
EXPECTED_STATUSES = {"pass", "fail", "skip"}
REQUIRED_SOURCE_MARKERS = {
    "streams": "streams/",
    "fetch": "fetch/",
}


HARNESS = r'''
import {
    ByteLengthQueuingStrategy,
    CountQueuingStrategy,
    ReadableByteStreamController,
    ReadableStream,
    ReadableStreamBYOBReader,
    ReadableStreamBYOBRequest,
    ReadableStreamDefaultController,
    ReadableStreamDefaultReader,
} from "@kedo/stream";

Object.assign(globalThis, {
    ByteLengthQueuingStrategy,
    CountQueuingStrategy,
    ReadableByteStreamController,
    ReadableStream,
    ReadableStreamBYOBReader,
    ReadableStreamBYOBRequest,
    ReadableStreamDefaultController,
    ReadableStreamDefaultReader,
    self: globalThis,
    window: globalThis,
});

const __kedoWptResults = [];
const __kedoWptPending = [];

class AssertionError extends Error {
    constructor(message) {
        super(message || "assertion failed");
        this.name = "AssertionError";
    }
}

function __format(value) {
    if (typeof value === "string") {
        return JSON.stringify(value);
    }
    if (typeof value === "number" || typeof value === "boolean" || value === null) {
        return String(value);
    }
    try {
        const encoded = JSON.stringify(value);
        return encoded === undefined ? String(value) : encoded;
    } catch (_) {
        return String(value);
    }
}

function __fail(message) {
    throw new AssertionError(message);
}

function __record(status, name, error) {
    const message = error ? String(error.stack || error.message || error) : "";
    __kedoWptResults.push({ status, name, message });
    const suffix = message ? `: ${message.split("\n")[0]}` : "";
    console.log(`[wpt:${status}] ${name}${suffix}`);
}

function __testContext() {
    return {
        unreached_func(message) {
            return function unreachableCallback() {
                __fail(message || "unexpected callback reached");
            };
        },
        step_func(callback) {
            return function steppedCallback(...args) {
                return callback(...args);
            };
        },
    };
}

globalThis.test = function test(callback, name = "(unnamed test)") {
    try {
        callback(__testContext());
        __record("PASS", name);
    } catch (error) {
        __record("FAIL", name, error);
    }
};

globalThis.promise_test = function promiseTest(callback, name = "(unnamed promise test)") {
    const pending = Promise.resolve()
        .then(() => callback(__testContext()))
        .then(
            () => __record("PASS", name),
            (error) => __record("FAIL", name, error),
        );
    __kedoWptPending.push(pending);
    return pending;
};

globalThis.assert_true = function assertTrue(value, message) {
    if (value !== true) {
        __fail(message || `expected true, got ${__format(value)}`);
    }
};

globalThis.assert_false = function assertFalse(value, message) {
    if (value !== false) {
        __fail(message || `expected false, got ${__format(value)}`);
    }
};

globalThis.assert_equals = function assertEquals(actual, expected, message) {
    if (actual !== expected) {
        __fail(message || `expected ${__format(expected)}, got ${__format(actual)}`);
    }
};

globalThis.assert_not_equals = function assertNotEquals(actual, expected, message) {
    if (actual === expected) {
        __fail(message || `expected values to differ, got ${__format(actual)}`);
    }
};

globalThis.assert_greater_than = function assertGreaterThan(actual, lowerBound, message) {
    if (!(actual > lowerBound)) {
        __fail(message || `expected ${__format(actual)} to be greater than ${__format(lowerBound)}`);
    }
};

globalThis.assert_unreached = function assertUnreached(message) {
    __fail(message || "unexpected code path reached");
};

globalThis.assert_array_equals = function assertArrayEquals(actual, expected, message) {
    if (!actual || actual.length !== expected.length) {
        __fail(message || `expected array length ${expected.length}, got ${actual && actual.length}`);
    }
    for (let i = 0; i < expected.length; i += 1) {
        if (actual[i] !== expected[i]) {
            __fail(message || `expected array[${i}] ${__format(expected[i])}, got ${__format(actual[i])}`);
        }
    }
};

globalThis.assert_object_equals = function assertObjectEquals(actual, expected, message) {
    const actualKeys = Object.keys(actual).sort();
    const expectedKeys = Object.keys(expected).sort();
    assert_array_equals(actualKeys, expectedKeys, message || "object keys differ");
    for (const key of expectedKeys) {
        assert_equals(actual[key], expected[key], message || `object property ${key} differs`);
    }
};

globalThis.assert_throws_js = function assertThrowsJs(expectedConstructor, callback, message) {
    let thrown = undefined;
    try {
        callback();
    } catch (error) {
        thrown = error;
    }
    if (thrown === undefined) {
        __fail(message || `expected ${expectedConstructor.name} to be thrown`);
    }
    if (!(thrown instanceof expectedConstructor)) {
        __fail(message || `expected ${expectedConstructor.name}, got ${thrown && thrown.constructor && thrown.constructor.name}`);
    }
};

globalThis.assert_throws_exactly = function assertThrowsExactly(expectedError, callback, message) {
    let thrown = undefined;
    try {
        callback();
    } catch (error) {
        thrown = error;
    }
    if (thrown === undefined) {
        __fail(message || `expected exact error ${__format(expectedError)} to be thrown`);
    }
    if (thrown !== expectedError) {
        __fail(message || `expected exact thrown value ${__format(expectedError)}, got ${__format(thrown)}`);
    }
};

globalThis.promise_rejects_js = async function promiseRejectsJs(_test, expectedConstructor, promise, message) {
    let thrown = undefined;
    try {
        await promise;
    } catch (error) {
        thrown = error;
    }
    if (thrown === undefined) {
        __fail(message || `expected promise to reject with ${expectedConstructor.name}`);
    }
    if (!(thrown instanceof expectedConstructor)) {
        __fail(message || `expected ${expectedConstructor.name}, got ${thrown && thrown.constructor && thrown.constructor.name}`);
    }
};

globalThis.promise_rejects_exactly = async function promiseRejectsExactly(_test, expectedError, promise, message) {
    let thrown = undefined;
    try {
        await promise;
    } catch (error) {
        thrown = error;
    }
    if (thrown === undefined) {
        __fail(message || `expected promise to reject with ${__format(expectedError)}`);
    }
    if (thrown !== expectedError) {
        __fail(message || `expected exact rejection ${__format(expectedError)}, got ${__format(thrown)}`);
    }
};

globalThis.format_value = __format;

globalThis.__kedoWptFinish = async function finishWptSmoke() {
    await Promise.allSettled(__kedoWptPending);
    const passed = __kedoWptResults.filter((result) => result.status === "PASS").length;
    const failed = __kedoWptResults.filter((result) => result.status === "FAIL").length;
    const summary = {
        total: __kedoWptResults.length,
        passed,
        failed,
        skipped: 0,
    };
    console.log(`WPT_SMOKE_SUMMARY ${JSON.stringify(summary)}`);
    if (failed > 0) {
        throw new Error(`${failed} WPT smoke assertion(s) failed`);
    }
};
'''


@dataclass(frozen=True)
class SmokeCase:
    case_id: str
    source: Path
    expected: str
    area: str
    feature: str
    notes: str


def cargo_command() -> list[str]:
    cargo = os.environ.get("CARGO")
    if cargo:
        return [cargo]

    cargo_path = shutil.which("cargo")
    if cargo_path:
        return [cargo_path]

    home_cargo = Path.home() / ".cargo" / "bin" / "cargo"
    return [str(home_cargo)]


def default_area(source: Path) -> str:
    source_name = source.as_posix()
    for area, marker in REQUIRED_SOURCE_MARKERS.items():
        if marker in source_name:
            return area
    return "unknown"


def optional_string(raw_case: dict, key: str, default: str) -> str:
    value = raw_case.get(key, default)
    if not isinstance(value, str):
        case_id = raw_case.get("id", "<unknown>")
        raise ValueError(f"WPT smoke case {case_id} field {key!r} must be a string")
    return value


def load_manifest(path: Path) -> list[SmokeCase]:
    raw_cases = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(raw_cases, list):
        raise ValueError(f"WPT smoke manifest must be a JSON array: {path}")

    cases = []
    seen_ids: set[str] = set()
    for index, raw_case in enumerate(raw_cases):
        if not isinstance(raw_case, dict):
            raise ValueError(f"WPT smoke manifest entry #{index} must be an object")

        case_id = raw_case.get("id")
        if not isinstance(case_id, str) or not case_id:
            raise ValueError(f"WPT smoke manifest entry #{index} must have a non-empty string id")

        if case_id in seen_ids:
            raise ValueError(f"duplicate WPT smoke case id: {case_id}")
        seen_ids.add(case_id)

        raw_source = raw_case.get("source")
        if not isinstance(raw_source, str) or not raw_source:
            raise ValueError(f"WPT smoke case {case_id} must have a non-empty string source")

        expected = raw_case.get("expected", "pass")
        if not isinstance(expected, str) or expected not in EXPECTED_STATUSES:
            allowed = ", ".join(sorted(EXPECTED_STATUSES))
            raise ValueError(f"WPT smoke case {case_id} has unsupported expected={expected!r}; expected one of {allowed}")

        source = Path(raw_case["source"])
        if not source.is_absolute():
            source = (REPO_DIR / source).resolve()
        area = optional_string(raw_case, "area", default_area(source))
        feature = optional_string(raw_case, "feature", case_id)
        notes = optional_string(raw_case, "notes", "")
        cases.append(
            SmokeCase(
                case_id=case_id,
                source=source,
                expected=expected,
                area=area,
                feature=feature,
                notes=notes,
            )
        )
    return cases


def validate_cases(cases: Iterable[SmokeCase]) -> None:
    cases = list(cases)
    if not cases:
        raise ValueError("WPT smoke manifest must include at least one case")

    missing_sources = [
        f"{case.case_id}: {case.source}"
        for case in cases
        if case.expected != "skip" and not case.source.exists()
    ]
    if missing_sources:
        joined = "\n  ".join(missing_sources)
        raise FileNotFoundError(f"WPT smoke source file(s) missing:\n  {joined}")

    source_names = [case.source.as_posix() for case in cases if case.expected != "skip"]
    missing_markers = [
        name
        for name, marker in REQUIRED_SOURCE_MARKERS.items()
        if not any(marker in source for source in source_names)
    ]
    if missing_markers:
        joined = ", ".join(missing_markers)
        raise ValueError(f"WPT smoke manifest must include at least one source for: {joined}")


def selected_cases(cases: Iterable[SmokeCase], requested: str | None) -> list[SmokeCase]:
    if requested is None:
        return list(cases)
    selected = [case for case in cases if case.case_id == requested]
    if not selected:
        raise SystemExit(f"unknown WPT smoke case: {requested}")
    return selected


def display_source(source: Path) -> str:
    try:
        return source.relative_to(WORKSPACE_DIR).as_posix()
    except ValueError:
        return source.as_posix()


def write_ledger(cases: Iterable[SmokeCase], ledger_path: Path) -> None:
    cases = list(cases)
    ledger_path.parent.mkdir(parents=True, exist_ok=True)

    totals: dict[str, int] = {}
    for case in cases:
        totals[case.expected] = totals.get(case.expected, 0) + 1

    lines = [
        "# WPT Smoke Ledger",
        "",
        "Generated from `tests/wpt/smoke.json` by `scripts/wpt_smoke.py`.",
        "The `expected` column is the linked-run acceptance target, not local",
        "evidence until `make wpt-smoke` runs against static rust-jsc.",
        "",
        "## Totals",
        "",
    ]
    for status in sorted(EXPECTED_STATUSES):
        lines.append(f"- `{status}`: {totals.get(status, 0)}")

    lines.extend(
        [
            "",
            "## Cases",
            "",
            "| Area | Feature | Case | Expected | Source | Notes |",
            "| --- | --- | --- | --- | --- | --- |",
        ]
    )
    for case in cases:
        notes = case.notes.replace("|", "\\|")
        lines.append(
            f"| {case.area} | {case.feature} | `{case.case_id}` | "
            f"`{case.expected}` | `{display_source(case.source)}` | {notes} |"
        )

    ledger_path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def strip_meta(source: str) -> str:
    lines = []
    for line in source.splitlines():
        if line.startswith("// META:"):
            continue
        lines.append(line)
    return "\n".join(lines)


def write_generated_case(case: SmokeCase, out_dir: Path) -> Path:
    if case.expected == "skip":
        return out_dir / "generated" / f"{case.case_id}.mjs"
    if not case.source.exists():
        raise FileNotFoundError(f"WPT source not found for {case.case_id}: {case.source}")

    generated_dir = out_dir / "generated"
    generated_dir.mkdir(parents=True, exist_ok=True)
    source = strip_meta(case.source.read_text(encoding="utf-8"))
    generated = generated_dir / f"{case.case_id}.mjs"
    generated.write_text(
        f"{HARNESS}\n// Source: {case.source.relative_to(WORKSPACE_DIR)}\n{source}\n\nawait globalThis.__kedoWptFinish();\n",
        encoding="utf-8",
    )
    return generated


def run_case(case: SmokeCase, generated: Path, out_dir: Path) -> tuple[str, int]:
    if case.expected == "skip":
        print(f"[wpt-smoke:skip] {case.case_id}")
        return ("skip", 0)

    logs_dir = out_dir / "logs"
    logs_dir.mkdir(parents=True, exist_ok=True)

    cmd = [
        *cargo_command(),
        "run",
        "--manifest-path",
        "./cli/Cargo.toml",
        "--",
        "run",
        str(generated),
    ]
    result = subprocess.run(
        cmd,
        cwd=REPO_DIR,
        env=os.environ.copy(),
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=False,
    )

    (logs_dir / f"{case.case_id}.stdout").write_text(result.stdout, encoding="utf-8")
    (logs_dir / f"{case.case_id}.stderr").write_text(result.stderr, encoding="utf-8")

    passed = result.returncode == 0
    if case.expected == "pass" and passed:
        print(f"[wpt-smoke:pass] {case.case_id}")
        return ("pass", 0)
    if case.expected == "fail" and not passed:
        print(f"[wpt-smoke:xfail] {case.case_id}")
        return ("xfail", 0)
    if case.expected == "fail" and passed:
        print(f"[wpt-smoke:xpass] {case.case_id}")
        return ("xpass", 1)

    print(f"[wpt-smoke:fail] {case.case_id}")
    print(f"  stdout: {logs_dir / f'{case.case_id}.stdout'}")
    print(f"  stderr: {logs_dir / f'{case.case_id}.stderr'}")
    return ("fail", 1)


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--manifest",
        type=Path,
        default=DEFAULT_MANIFEST,
        help="JSON smoke manifest path",
    )
    parser.add_argument(
        "--out-dir",
        type=Path,
        default=DEFAULT_OUT_DIR,
        help="Generated fixture and log output directory",
    )
    parser.add_argument("--case", help="Run a single smoke case id")
    parser.add_argument("--list", action="store_true", help="List configured smoke cases")
    parser.add_argument(
        "--prepare-only",
        action="store_true",
        help="Generate adapted fixtures without running KedoJS",
    )
    parser.add_argument(
        "--validate-only",
        action="store_true",
        help="Validate the manifest and source files without generating fixtures",
    )
    parser.add_argument(
        "--write-ledger",
        type=Path,
        help="Write a Markdown manifest ledger without running KedoJS",
    )
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    try:
        manifest_cases = load_manifest(args.manifest)
        validate_cases(manifest_cases)
        cases = selected_cases(manifest_cases, args.case)
    except (OSError, ValueError) as error:
        print(f"[wpt-smoke:fail] {error}", file=sys.stderr)
        return 1

    if args.write_ledger:
        write_ledger(manifest_cases, args.write_ledger)
        print(f"WPT smoke ledger written: {args.write_ledger}")

    if args.validate_only:
        print(f"WPT smoke manifest valid: {args.manifest} ({len(manifest_cases)} cases)")
        return 0

    if args.list:
        for case in cases:
            print(f"{case.case_id}\t{case.area}\t{case.feature}\t{case.expected}\t{case.source}")
        return 0

    total_failures = 0
    statuses: dict[str, int] = {}
    for case in cases:
        try:
            generated = write_generated_case(case, args.out_dir)
        except OSError as error:
            print(f"[wpt-smoke:fail] {case.case_id}: {error}", file=sys.stderr)
            total_failures += 1
            continue

        if args.prepare_only:
            print(f"[wpt-smoke:prepared] {case.case_id}: {generated}")
            continue

        status, failures = run_case(case, generated, args.out_dir)
        statuses[status] = statuses.get(status, 0) + 1
        total_failures += failures

    if not args.prepare_only:
        print(f"WPT smoke totals: {json.dumps(statuses, sort_keys=True)}")
    return 1 if total_failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
