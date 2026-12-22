#!/usr/bin/env python3
"""skips.py COMMAND...: runs a command that runs tests and lists, at its end, every test that skipped
(docs/spec/07-tests.md §9.2). A runner hides a passing test's output, so `faraday-test-support`'s
`skip` writes a line to the file FARADAY_SKIPS_FILE names; this sets it, and prints the file when the
command is done, whether or not it passed. Under another run of this script the outer one lists
them. Exits as the command does. The standard library only."""
import os
import subprocess
import sys
import tempfile
from pathlib import Path

VAR = "FARADAY_SKIPS_FILE"


def main(argv):
    if not argv:
        print("skips.py: no command", file=sys.stderr)
        return 2
    if os.environ.get(VAR):
        return subprocess.call(argv)
    handle, name = tempfile.mkstemp(prefix="faraday-skips-")
    os.close(handle)
    try:
        status = subprocess.call(argv, env={**os.environ, VAR: name})
        lines = sorted(set(Path(name).read_text(encoding="utf-8").splitlines()))
        if lines:
            print(f"\n{len(lines)} skipped:", *(f"  {line}" for line in lines), sep="\n", flush=True)
        return status
    finally:
        os.unlink(name)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
