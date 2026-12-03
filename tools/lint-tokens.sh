#!/usr/bin/env bash
# Design-token lint (docs/DESIGN.md §3).
#
# A new dimension, size, ratio or timing of the design system is a name in
# kit/faraday-tokens/src/, so that changing a number changes it
# everywhere and a review is settled by editing one file, and a colour on
# a screen is one of Material 3's colour roles, from faraday-tokens' palette
# (docs/THEMES.md). Three checks:
#
# 1. (Main's widgets check has no directory on next: its files are the kit's components, counted in 2.)
#
# 2. The screens still hold numbers written in place from before this rule
#    was checked there. tools/lint-tokens.counts holds, per crate, how many
#    decimal literals the rule below flags in kit/faraday-{atoms,molecules,organisms,
#    organisms-online,templates}/src/ and the app's present, page and screen files, one `crate count` line each. A count above
#    the file fails: name the new numbers as tokens. A count below the
#    file also fails: lower the number in the file to the new count, so the
#    ratchet only ever tightens. A change that names numbers lowers the
#    count in the same commit.
#
# 3. The screens' colours: a colour written in place (`Color::rgb(` or
#    `Color::rgba(`) in app/ (the Starter's crates and roots/faraday-starter-shell
#    with no count), outside comments and the test module,
#    is counted the same way, one `crate:colour count` line each in
#    tools/lint-tokens.counts. The few there are stand for something
#    outside the theme (a physical die's colour); a new colour is a role,
#    or a named colour in faraday-tokens' palette.
#
# Not checked: tokens.rs itself, which is where the numbers live, and
# faraday-tokens' palette, which is where the colours live.
#
# A decimal literal is allowed when it is:
#   - 0.0, 0.5, 1.0 or 2.0 (an origin, a half, a whole, a halving)
#   - on a line that sets a flex weight (`.weight(`)
#   - inside a comment, a doc comment or a string literal
#   - in the file's `#[cfg(test)]` module, where a test names the
#     reference sizes it solves at
#   - between the markers `lint-tokens: sample data` and
#     `lint-tokens: end sample data`
#
# Run from the repository root; `just lint` does.
set -u
cd "$(dirname "$0")/.."

TOKENS="kit/faraday-tokens/src"
COUNTS="tools/lint-tokens.counts"

status=0

if [ ! -d "$TOKENS" ]; then
    echo "lint-tokens: missing $TOKENS"
    exit 1
fi

# Prints "file:line: literal" for each flagged literal in the files given.
scan() {
    for f in "$@"; do
        [ -f "$f" ] || continue
        awk -v file="$f" '
            # The test module names the reference sizes it solves at.
            /^#\[cfg\(test\)\]/ { exit }
            /lint-tokens: end sample data/ { sample = 0; next }
            /lint-tokens: sample data/ { sample = 1; next }
            sample { next }
            {
                line = $0
                sub(/\/\/.*/, "", line)
                gsub(/"[^"]*"/, "\"\"", line)
                if (line ~ /\.weight\(/) next
                while (match(line, /[0-9]+\.[0-9]+/)) {
                    v = substr(line, RSTART, RLENGTH)
                    if (v != "0.0" && v != "0.5" && v != "1.0" && v != "2.0")
                        printf "%s:%d: %s\n", file, NR, v
                    line = substr(line, RSTART + RLENGTH)
                }
            }
        ' "$f" 2>&1 || echo "$f: awk failed (exit $?)"
    done
}

# Prints "file:line" for each colour written in place in the files given.
scan_colours() {
    for f in "$@"; do
        [ -f "$f" ] || continue
        awk -v file="$f" '
            /^#\[cfg\(test\)\]/ { exit }
            {
                line = $0
                sub(/\/\/.*/, "", line)
                gsub(/"[^"]*"/, "\"\"", line)
                n = gsub(/Color::rgba?\(/, "", line)
                for (i = 0; i < n; i++) printf "%s:%d\n", file, NR
            }
        ' "$f" 2>&1 || echo "$f: awk failed (exit $?)"
    done
}

files_of() {
    find "$1" -name '*.rs' | sort
}

# 1. The widgets: none.
if [ ! -f "$COUNTS" ]; then
    echo "lint-tokens: missing $COUNTS"
    exit 1
fi

# The files whose numbers are counted: the kit and the app's screen files.
not_tests() {
    grep -vE '/(tests|[a-z_]*_tests|tests_[a-z_]*)\.rs$'
}
number_files() {
    for k in atoms molecules organisms organisms-online templates; do
        files_of "kit/faraday-$k/src"
    done | not_tests
    find app -path '*/src/*' -name '*.rs' | grep -E '/(present|page|screen)[a-z_]*\.rs$' | grep -v 'faraday-starter' | not_tests
}
mapfile -t NUMFILES < <(number_files | sort)
mapfile -t COREFILES < <(find app -path '*/src/*' -name '*.rs' | grep -v 'faraday-starter' | not_tests | sort)
core_colours=$(scan_colours "${COREFILES[@]}" | wc -l)

# "path count" for every counted file that has a literal.
current_counts() {
    scan "${NUMFILES[@]}" | sed 's/:[0-9]*: .*//' | sort | uniq -c | awk '{ print $2, $1 }'
    echo "app:colour $core_colours"
}

if [ "${1:-}" = "--write" ]; then
    {
        echo "# Held by tools/lint-tokens.sh: per file, how many decimal literals it still"
        echo "# writes in place, and the app's colours written in place. A count"
        echo "# only falls; tools/lint-tokens.sh --write lowers it."
        current_counts
    } > "$COUNTS"
    echo "lint-tokens: wrote $COUNTS"
    exit 0
fi

seen=" "
while read -r name want; do
    case "$name" in "" | "#"*) continue ;; esac
    if [ "$name" = "app:colour" ]; then
        have=$core_colours
        what="colours written in place"
        fix="use a colour role, or name the colour in faraday-tokens' palette"
    else
        seen="$seen$name "
        if [ ! -f "$name" ]; then
            echo "lint-tokens: $COUNTS names a file that is not there: $name"
            status=1
            continue
        fi
        have=$(scan "$name" | wc -l)
        what="layout numbers written in place"
        fix="name the new numbers as tokens in $TOKENS"
    fi
    if [ "$have" -gt "$want" ]; then
        echo "lint-tokens: $name has $have $what, $COUNTS allows $want; $fix"
        status=1
    elif [ "$have" -lt "$want" ]; then
        echo "lint-tokens: $name has $have $what, $COUNTS says $want; lower it with tools/lint-tokens.sh --write"
        status=1
    fi
done < "$COUNTS"
if ! grep -q '^app:colour ' "$COUNTS"; then
    echo "lint-tokens: app:colour has no line in $COUNTS"
    status=1
fi
# A counted file with a literal and no line allows none.
hits=$(scan "${NUMFILES[@]}" | while IFS= read -r l; do
    f=${l%%:*}
    case "$seen" in *" $f "*) ;; *) echo "$l" ;; esac
done)
if [ -n "$hits" ]; then
    echo "lint-tokens: layout number written in a file with no count in $COUNTS; name it in $TOKENS"
    echo "$hits"
    status=1
fi

# 3. The screens' colours. faraday-core keeps a count (above): the few
# there stand for something outside the theme (a physical die's colour).
# faraday-starter: none.
mapfile -t STARTER < <({ find app -path '*/src/*' -name '*.rs' -path '*faraday-starter*'; files_of roots/faraday-starter-shell/src; } | not_tests | sort)
hits=$(scan_colours "${STARTER[@]}")
if [ -n "$hits" ]; then
    echo "lint-tokens: colour written in place in the Starter; use a colour role"
    echo "$hits"
    status=1
fi

if [ "$status" -eq 0 ]; then
    echo "lint-tokens: ok"
fi
exit "$status"
