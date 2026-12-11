"""Compares the warnings of clippy for Android with the known ones.

Usage: python3 scripts/android-clippy-check.py <clippy output> <baseline>

The Android workflow (.github/workflows/android.yml) runs clippy for
arm64-v8a and gives its output to this script. The desktop jobs treat every
warning as an error; the Android build had warnings already when its job
was added, so the job fails only on new ones: a warning in a file that had
none of that kind, or more of a kind in a file than the baseline lists.
Line numbers are left out, so that an edit elsewhere in the file does not
count as a new warning.

The baseline (scripts/android-clippy-baseline.txt) holds one line per kind
and file: "<count> <file> | <warning>". When warnings are fixed, the run
says so and prints the shorter list: copy it into the baseline in the same
pull request, so that they cannot come back. An empty baseline is the
desktop rule, every warning an error.
"""

import collections
import re
import sys

WARNING = re.compile(r"^warning: (.+)$")
LOCATION = re.compile(r"^\s*--> (.+?):(\d+):\d+$")
# cargo's summaries ("`crate` (lib) generated 3 warnings"), not warnings
SUMMARY = re.compile(r"generated \d+ warnings?|^`[^`]+` \(")


def current(path):
    """{(file, warning): count}, each warning counted once per line (the lib
    and its tests report the same one twice)."""
    seen = set()
    lines = open(path, encoding="utf-8", errors="replace").read().splitlines()
    for i, line in enumerate(lines):
        m = WARNING.match(line)
        if not m or SUMMARY.search(m[1]):
            continue
        for nxt in lines[i + 1 : i + 4]:
            loc = LOCATION.match(nxt)
            if loc:
                seen.add((loc[1].replace("\\", "/"), int(loc[2]), m[1].strip()))
                break
    counts = collections.Counter((f, w) for f, _, w in seen)
    return counts


def baseline(path):
    counts = collections.Counter()
    for line in open(path, encoding="utf-8").read().splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        count, rest = line.split(" ", 1)
        file, warning = rest.split(" | ", 1)
        counts[(file.strip(), warning.strip())] = int(count)
    return counts


def table(counts):
    return "\n".join(f"{n} {f} | {w}" for (f, w), n in sorted(counts.items()))


def main():
    now, known = current(sys.argv[1]), baseline(sys.argv[2])
    new = {k: n - known.get(k, 0) for k, n in now.items() if n > known.get(k, 0)}
    fixed = {k: n - now.get(k, 0) for k, n in known.items() if n > now.get(k, 0)}
    print(f"{sum(now.values())} warnings, {sum(known.values())} in the baseline")
    if fixed:
        print(f"\n{sum(fixed.values())} warnings of the baseline are gone; the baseline can become:\n")
        print(table(now) or "(empty)")
    if new:
        print()
        for (f, w), n in sorted(new.items()):
            print(f"::error file={f}::{n} new clippy warning(s) on Android: {w}")
        print("\nFix them (the full clippy output is above). Only if a warning cannot be fixed")
        print("now, add it to scripts/android-clippy-baseline.txt and say why in the pull request.")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
