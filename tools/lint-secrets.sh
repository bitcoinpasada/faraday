#!/usr/bin/env bash
# Secret-hygiene lint for every core, app, kit and runtime crate (docs/spec/01-layers.md K-2),
# and the secret state of the disk, storage, scanner and grant adapters.
#
# Rule 1 is applied to every file under src/ of core/, app/, kit/ and runtime/; rule 3 to every
# file of those crates and the four adapters (test modules named tests.rs, *_tests.rs and tests_*.rs,
# and the derive crates, excepted) that names a secret type, and to NAMELESS below:
#   1. No output or logging macros: println!, eprintln!, print!, eprint!,
#      dbg!, log::, tracing::. Tests that need to print live under tests/
#      (integration tests), or use assert! only.
#   2. A secret type derives none of Clone, PartialEq or Debug and has no
#      Display impl: held by costs-lint's secret-types check
#      (tools/costs-lint/src/secret_types.rs, docs/SECRET-LEAKS.md §6), which
#      reads the secret type names from tools/secret-names.txt as this file
#      does.
# Applied to the files that handle secret material, currently
# core/faraday-crypto/src/secret.rs (secrets, seeds and mnemonics),
# core/faraday-bip/src/bip39.rs (mnemonics, entropy, seeds),
#   core/faraday-bip/src/slip39.rs (SLIP-39 shares and master secrets),
#   core/faraday-bip/src/codex32/ (mod.rs: codex32 secrets, shares and master
#     seeds; worksheet.rs: the worksheets of a set's strings; fresh.rs: a set
#     made from fresh entropy; correct.rs: a damaged string and the
#     correction proposed for it),
#   core/faraday-bip/src/silent.rs (a silent payments wallet's scan private
#     key, the label tweaks and the shared secrets it derives, and the
#     BIP-392 key expression that carries the scan key as text),
# core/faraday-bip/src/keys.rs,
# core/faraday-bip/src/bip85.rs (the WIF, extended private key, raw bytes and
#   passwords BIP-85 derives, which are as secret as the key they came
#   from) and
# core/faraday-bip/src/xkey.rs (private keys), core/faraday-bip/src/wif.rs (a
# single private key read from a WIF), core/faraday-entropy/src/ (one file a source)
# (rolls, flips, raw entropy), core/faraday-bip/src/aez.rs and aezeed.rs (an
# LND seed's words and entropy), core/faraday-bip/src/vanity.rs (the
# candidate passphrase each grind tests); in faraday/faraday-core/src/,
# word_entry.rs (the words typed on a list's own keyboard), quiz.rs (quiz
# candidates) and grind.rs (the counter a vanity grind appends to a
# passphrase, which is part of one); and
# faraday/faraday-vault/src/layouts.rs (the payloads a vault record holds),
# faraday/faraday-vault/src/contents.rs and contents/tree.rs (the TOML a vault
# holds: seed words, passphrases and notes as wiped text, and its keys),
# faraday/faraday-vault/src/kdbx/keyfile.rs (a key file's key),
# faraday/faraday-pgp/src/paperkey.rs faraday/faraday-pgp/src/secret.rs (a GPG key's paperkey read back: its
#   lines, its data and the secret parts in it):
#   3. No heap text: the tokens `String`, `Arc<str>`, `Box<str>`, `alloc::string`, `to_string`,
#      `to_owned`, `format!` and `.into_owned()` may not appear, in code or
#      comments, and neither may the calls that build a String from other
#      text: `.join(` with an argument (not `.join()`), `<[_]>::join(`,
#      `.concat()`, `.to_lowercase(`, `.to_uppercase(`, `str::to_lowercase`,
#      `str::to_uppercase`, `.to_ascii_lowercase(`, `.to_ascii_uppercase(`,
#      `.replace(` and `.replacen(` with a pattern and a replacement, and
#      `.repeat(`; a receiver named c, ch, b, i, j, x, d or index or written
#      `char::from(..)` is a char or a byte (see BUILDERS). Words are u16
#      indices; text is `&str` borrowed from the embedded lists.
#      What a hit is not (live_hits, below): a comment line; a line that says
#      `// public text: <what>` with a reason (the one marker, for a heap
#      text or a builder whose value is public: a name, a path, a count, a
#      fingerprint; a marker with no reason is a hit); a line in the test
#      module that closes the file (`#[cfg(test)]` then `mod name {`, its
#      closing brace the file's last non-blank line; a `mod name;` line, a
#      test function or a module in the middle switches nothing off); a line
#      whose only heap text is `Zeroizing<String>` or a capitalised enum
#      variant path such as `Item::String(` (not `Value::String(`, serde_json's).
#      Two lines of other kinds: a byte-string literal holding the KDBX XML
#      element `<String>`, which the vault's xml/mod.rs writes into a
#      document, and in core/faraday-text/src/text.rs the one line
#      `use alloc::string::String as Buf;`, the import of the wiping text's own
#      buffer type, which every path that grows or shrinks it wipes the old
#      one of and which no public method returns, takes or exposes.
#      A file is a secret file when it names a secret type (the names in
#      tools/secret-names.txt, `Zeroize`, `ZeroizeOnDrop`, `zeroize`, or a
#      derive of `Wipe`, faraday-crypto's derive of a secret type) or is in
#      NAMELESS. SECRET_FILES is worked out below, not listed: the non-test
#      source files of type_files that name a secret type, plus NAMELESS, so a
#      new module is found without anyone adding it. The wiping text
#      `Text` of faraday_text carries every shown string and is not a secret
#      type: a file naming only it is not read. NAMELESS (with its reasons)
#      holds the files that hold a secret and name no secret type; it only
#      adds files to the check, never removes one; one that now names a secret
#      type is reported. It is the one hand list. The files type_files leaves
#      out (the shells, tools, fuzz and the Starter) are not read by this check.
#
# Rule 4, the key boundary (clippy's, below), rule 5, the dev card's reports, and rule 6, the
# test allocator, are described where they are checked, below.
#
# Exits non-zero on any hit and prints each offending line. Run from the
# repository root; `just lint` does.
set -u
cd "$(dirname "$0")/.."

status=0

report() {
    # $1 = rule description, $2 = matching lines (empty when clean)
    if [ -n "$2" ]; then
        echo "lint-secrets: $1"
        echo "$2"
        status=1
    fi
}

src_files() {
    find core app kit runtime -path '*/src/*' -name '*.rs' | sort
}

# Every non-test source file that can name a secret type: core/ and faraday/,
# but not tests/, examples/, benches/ and fuzz/, the Starter (which runs
# on an online computer and holds test data), the shells and tools.
type_files() {
    find core app kit runtime adapters/faraday-disk adapters/faraday-storage adapters/faraday-scanner adapters/faraday-grant -path '*/src/*' -name '*.rs' \
        -not -path '*/tests/*' -not -path '*/examples/*' -not -path '*/benches/*' \
        -not -path '*/faraday-starter*' -not -path 'app/kernel/faraday-kernel-derive/*' -not -path 'core/faraday-crypto-derive/*' \
        -not -name 'tests.rs' -not -name '*_tests.rs' -not -name 'tests_*.rs' | sort
}
# A secret type, by name: the wiping types, faraday-keys' holders (Held,
# HeldSet, HeldItem, HeldAezeed), the key boundary's key types and anything that
# wipes itself. The type names are tools/secret-names.txt, which costs-lint's
# secret-types check reads too: one list.
SECRET_TYPES=$(grep -vE '^[[:space:]]*(#|$)' tools/secret-names.txt | sed -E 's/\*$/[A-Za-z]*/' | paste -sd'|')
SECRET_NAMES="\\b(${SECRET_TYPES}|Zeroize|ZeroizeOnDrop)\\b|\\bzeroize\\b|derive\\([^)]*\\bWipe\\b"

# Rule 1: output and logging macros.
report "output/logging macro in core source (rule 1)" \
    "$(src_files | xargs grep -nE '\b(println|eprintln|print|eprint|dbg)!|\b(log|tracing)::' \
        | grep -vE '^runtime/faraday-runtime/src/[a-z_]+\.rs:[0-9]+:(use crate::log::|pub use log::)')"

# Rule 2, a secret type derives no Clone, PartialEq or Debug and has no
# Display impl, is held by costs-lint (tools/costs-lint/src/secret_types.rs),
# which reads the secret type names from tools/secret-names.txt as this file
# does.

# Rule 3: no heap text in the files that hold secret material. A file holds
# secret material when it names a secret type (SECRET_NAMES: the names of
# tools/secret-names.txt, Zeroize, ZeroizeOnDrop, zeroize; the wiping text
# Text of faraday_text carries every shown string and is not one): SECRET_FILES
# is worked out below from the files type_files lists, plus NAMELESS. The one
# hand list is NAMELESS.
# Files that hold a secret without naming a secret type, each with why (a file
# naming only the wiping text `Text` is not selected, so each is listed; the
# list adds files to the check and removes none):
#   codex32/fresh.rs          makes shares from entropy through the types of mod.rs
#   faraday-text lib          declares and documents the wiping text type of text.rs
#   faraday-bip json.rs       reads any JSON file, an Electrum wallet with a seed or an xprv among them,
#                             into wiping Text
#   codex-shares body.rs, cell_view.rs, correct_screen.rs, screen.rs
#                             the codex32 secret and shares as the person types and checks them
#   codex-shares dice_view.rs, kit organisms dice_sheet.rs
#                             the die bits and the share character they pick
#   backup board/codex32.rs   the codex32 strings a backup board lists
#   faraday-present words.rs  the candidates of the seed word being typed
#   faraday-present kef_code.rs  the code of a KEF-encrypted key (a secret QR)
#   faraday-randomness own.rs the dice rolls, flips and camera noise a source holds
#   faraday-session together.rs  the seeds and codex32 sets found together
#   faraday-convert set.rs    the SLIP-39 shares typed to be converted
NAMELESS="core/faraday-bip/src/codex32/fresh.rs core/faraday-text/src/lib.rs core/faraday-bip/src/json.rs
    app/features/faraday-codex-shares/src/body.rs app/features/faraday-codex-shares/src/cell_view.rs
    app/features/faraday-codex-shares/src/correct_screen.rs app/features/faraday-codex-shares/src/screen.rs
    app/features/faraday-codex-shares/src/dice_view.rs kit/faraday-organisms/src/dice_sheet.rs
    app/features/faraday-backup/src/board/codex32.rs app/kernel/faraday-present/src/words.rs
    app/kernel/faraday-present/src/kef_code.rs app/features/faraday-randomness/src/own.rs
    app/owners/faraday-session/src/together.rs app/features/faraday-convert/src/set.rs"
names_secret() { grep -qE "$SECRET_NAMES" "$1"; }
SECRET_FILES=$({ for f in $(type_files); do
    names_secret "$f" && echo "$f"
done; echo $NAMELESS | tr ' ' '\n'; } | sort -u)
# One path per line above; the checks below match a path between spaces.
SECRET_FILES=$(echo $SECRET_FILES)
# A character is never encoded into a bare stack array in a held file: the
# array is not wiped, so a seed word's or a passphrase's last character would
# stay on the stack. Text::from_char and the wiping text's own push do it.
for f in $SECRET_FILES; do
    [ -f "$f" ] || continue
    if grep -nE 'encode_utf8\(&mut \[' "$f" | grep -v '^[0-9]*:[[:space:]]*//' | grep -q .; then
        echo "lint-secrets: $f encodes a character into an unwiped stack array (use Text::from_char)"
        status=1
    fi
done
missing=$(for f in $NAMELESS; do
    [ -f "$f" ] || echo "$f: missing"
done)
report "NAMELESS is out of date (rule 3)" "$missing"
redundant=$(for f in $NAMELESS; do
    [ -f "$f" ] && names_secret "$f" && echo "$f"
done)
report "a file in NAMELESS that now names a secret type (rule 3; remove it from NAMELESS)" "$redundant"
# The text builders: the type, its macros and the calls that make a String.
HEAP_TEXT='\bString\b|\b(Arc|Box)<str>|alloc::string|\bto_string\b|\bto_owned\b|\bformat!|\.into_owned\(\)'
# The calls that build a String (or a Vec) from other text. A line that holds
# one of them but not text (a char or a byte, a Vec of bytes, an Option, a
# path) says so with a `// public text: <what>` comment on the line; a file that
# builds only paths with `.join(` is in PATH_FILES, with its reason.
BUILDERS='\.join\([^)]|<\[_\]>::join\(|\.concat\(\)|\bstr::to_(lower|upper)case\b|\.to_(lower|upper)case\(|\.to_ascii_(lower|upper)case\(|\.replacen?\([^,()]*(\([^()]*\))?[^,()]*,|\.repeat\('
# `.to_ascii_lowercase()` on a char or a byte makes no text: a receiver named
# c, ch, b, i, j, x, d or index, or `char::from(..)`, is one.
CHARS='(^|[^A-Za-z0-9_.])(c|ch|b|i|j|x|d|index)\.to_ascii_(lower|upper)case\(|char::from\([^()]*\)\.to_ascii_(lower|upper)case\('
# Files whose `.join(` is a path's, each with why:
#   faraday-disk lib.rs, faraday-files lib.rs, faraday-storage lib.rs   build file system paths
PATH_FILES="adapters/faraday-disk/src/lib.rs core/faraday-files/src/lib.rs adapters/faraday-storage/src/lib.rs"
# What a hit of rule 3 is not. Lines of `f:n:text` come in on stdin; these go:
#   a comment line (its words are no value);
#   a line that says `// public text:` and what it is (a count, a name, a
#     fingerprint, an address: shown or kept as it is on the screen and in the
#     files, never typed or derived from a secret); with no reason it stays;
#   a line in the test module that closes the file: `#[cfg(test)]`, then
#     `mod name {`, whose closing brace is the file's last non-blank line (it
#     is built for tests only, the same ground as the test files left out of
#     type_files); a `mod name;` line, a `#[cfg(test)]` function or a module
#     in the middle of the file switches nothing off;
#   a line whose only heap text is `Zeroizing<String>` (it wipes) or the
#     name of an enum's variant, `Path::String` with a capital before the
#     `::` (a name of a type's own API; `Value::String`, serde_json's, stays a
#     hit, and so does a `String` after a lower-case path such as
#     `std::string::String`).
test_start() {
    awk '/^#\[cfg\(test\)\]$/ { p = NR; next }
        p && NR == p + 1 && /^(pub(\([a-z]+\))? )?mod [a-z_]+ \{$/ { s = p; p = 0; next }
        { p = 0 }
        /^}/ { if (s) { cs = s; ce = NR; s = 0 } else { cs = 0 } }
        /[^[:space:]]/ { last = NR }
        END { if (cs && ce == last) print cs }' "$1"
}
live_hits() {
    # $1 = heap (the line is heap text) or builders (the line builds it)
    local f n rest last_f="" start=""
    while IFS=: read -r f n rest; do
        if [ "$f" != "$last_f" ]; then
            start=$(test_start "$f")
            last_f=$f
        fi
        [ -n "$start" ] && [ "$n" -ge "$start" ] && continue
        grep -qE '^[[:space:]]*//' <<< "$rest" && continue
        grep -qE '// public text: *[^[:space:]]' <<< "$rest" && continue
        if [ "$1" = heap ]; then
            grep -qE "$HEAP_TEXT" <<< "$(sed -E 's/Zeroizing<String>//g; s/\bValue::String/Value::\x01String/g; s/\b[A-Z][A-Za-z0-9]*::String\b//g' <<< "$rest")" || continue
        fi
        echo "$f:$n:$rest"
    done
}
builders=$(grep -nE "$BUILDERS" $SECRET_FILES | grep -vE "$CHARS" \
    | while IFS=: read -r f n rest; do
        case " $PATH_FILES " in *" $f "*) case "$rest" in *'.join('*) ! grep -qE '\.(concat|repeat|replacen?|to_[a-z_]*case)\(' <<< "$rest" && continue ;; esac ;; esac
        echo "$f:$n:$rest"
    done | live_hits builders)
heap_hits=$( { grep -nE "$HEAP_TEXT" $SECRET_FILES \
        | grep -vE 'b"[^"]*</?String>|^[^:]+:[0-9]+: +[a-z0-9_]+: "String",$' \
        | grep -vE '^core/faraday-text/src/text\.rs:[0-9]+:use alloc::string::String as Buf;$' \
        | live_hits heap; echo "$builders"; } | grep . | sort -t: -k1,1 -k2,2n -u)
# The hits are held at a count for each crate, in tools/lint-secrets.json (`{"<crate dir>": n}`):
# a count only falls. A crate over its count, or with none, lists its hits; one under its count
# says to lower it, so that it cannot rise back.
HELD_FILE=tools/lint-secrets.json
held_names=$( { grep -oE '"[^"]+": *[0-9]+' "$HELD_FILE" | sed -E 's/^"([^"]+)".*/\1/'; \
    echo "$heap_hits" | cut -d: -f1 | sed -E 's,/src/.*$,,'; } | grep . | sort -u)
over=""
for name in $held_names; do
    found=$(echo "$heap_hits" | grep -c "^$name/src/")
    held=$(grep -oE "\"$name\": *[0-9]+" "$HELD_FILE" | grep -oE '[0-9]+$')
    held=${held:-0}
    if [ "$found" -gt "$held" ]; then
        over="$over$(echo "$heap_hits" | grep "^$name/src/" | sed "s,\$, (the crate holds $found over its $held in $HELD_FILE),")
"
    elif [ "$found" -lt "$held" ]; then
        over="$over$HELD_FILE: $name has $found heap text lines, under its $held: lower its line
"
    fi
done
report "heap text in secret-handling source (rule 3)" "$(echo "$over" | grep .)"
report "a // public text: marker with no reason (rule 3)" \
    "$(grep -nE '// public text:[[:space:]]*$' $SECRET_FILES)"

# Rule 4, the key boundary (docs/KEYS.md), is clippy's: the `disallowed-types`
# and `disallowed-methods` entries marked "key boundary" in faraday/clippy.toml
# (and faraday-kef's copy of them) refuse key material, seed words, the
# primitive crates' secret-taking functions, codex32 sets and a held secret
# taken out of its guard in every crate under faraday/ but the ones that make
# them (faraday-keys, -vault, -pgp and -sb, whose own clippy.toml has none).
# A legitimate use carries `#[expect(clippy::disallowed_types, reason = ...)]`
# or `#[expect(clippy::disallowed_methods, reason = ...)]`; tools/clippy.py
# fails when the copies of the entries differ.
in_code() {
    # $1 = pattern; the files follow. Comment lines are skipped.
    local re=$1
    shift
    grep -nE "$re" "$@" | grep -vE '^[^:]+:[0-9]+:[[:space:]]*//'
}

# Rule 5: the dev card's reports. faraday-boot-report.txt and
# faraday-timings.txt are written by the files below, and hold the kernel's
# log and files, the shell's own clock and the core's counts of costly
# work, never what a person typed or chose. In code (comments are
# skipped), these files
#   5a. do not name the app, its storage requests or its events, a key or
#       a vault (Faraday, StorageCommand, StorageEvent, faraday_shell_api,
#       faraday_keys, faraday_vault): they never hold the app's state;
#   5b. reach faraday-core only through its counts of costly work
#       (faraday_core::work, whose vault notes carry a cost and an
#       outcome and nothing else) and its fade counts (FadeCounts).
# A writer named here and not in the tree is a failure, as on main: a
# renamed or moved writer would otherwise leave rule 5 holding nothing. The
# rules then read the writers that are there.
REPORT_LIST="adapters/faraday-stick-adapter/src/bootreport.rs adapters/faraday-stick-adapter/src/timings.rs adapters/faraday-stick-adapter/src/system.rs adapters/faraday-stick-adapter/src/radios.rs"
REPORT_FILES=""
for f in $REPORT_LIST; do
    if [ -f "$f" ]; then
        REPORT_FILES="$REPORT_FILES $f"
    else
        echo "lint-secrets: missing $f (update REPORT_FILES)"
        status=1
    fi
done
# shellcheck disable=SC2086 # the list is split on purpose
report "the app's state in a dev report's writer (rule 5a)" \
    "$(in_code '\bFaraday\b|\bStorage(Command|Event)\b|\bfaraday_(shell_api|keys|vault)\b' $REPORT_FILES)"
# shellcheck disable=SC2086
report "faraday-core reached past its work counts in a dev report's writer (rule 5b)" \
    "$(in_code '\bfaraday_core::' $REPORT_FILES | grep -vE '\bfaraday_core::(work|FadeCounts)\b')"

# Rule 6: the test allocator stays out of every shipped crate
# (docs/SECRET-LEAKS.md §8 and §10, F181, F250). No Cargo.toml under the
# repository (except target/ and out/) names faraday-leak-scan outside a
# dev-dependencies table, `[target.'...'.dev-dependencies]` and
# `[dev-dependencies.faraday-leak-scan]` included. The crate's own [package]
# and the workspace's [workspace] members list are not a dependency.
leak_scan_outside_dev() {
    awk '
        /^[[:space:]]*\[/ {
            table = $0
            sub(/^[[:space:]]*/, "", table)
            sub(/[[:space:]]*(#.*)?$/, "", table)
            next
        }
        /faraday-leak-scan/ {
            if (table ~ /^\[workspace\]$/ || table ~ /^\[package\]$/) next
            if (table ~ /dev-dependencies(\.faraday-leak-scan)?\]$/) next
            if ($0 ~ /^[[:space:]]*#/) next
            printf "%s: faraday-leak-scan in %s\n", FILENAME, (table == "" ? "the top of the file" : table)
        }
    ' "$@"
}
leak_scan_headers() {
    grep -nE '^[[:space:]]*\[.*faraday-leak-scan' "$@" \
        | grep -vE 'dev-dependencies\.faraday-leak-scan\]' \
        | sed -E 's/^([^:]*):[0-9]+:[[:space:]]*(.*)$/\1: faraday-leak-scan in \2/'
}
# shellcheck disable=SC2046 # the manifest list is split on purpose
report "the test allocator faraday-leak-scan outside a dev-dependencies table (rule 6)" \
    "$({ leak_scan_outside_dev $(find . \( -path ./target -o -path ./out -o -path ./.git -o -path ./.claude \) -prune -o -name Cargo.toml -print | sort); leak_scan_headers $(find . \( -path ./target -o -path ./out -o -path ./.git -o -path ./.claude \) -prune -o -name Cargo.toml -print | sort); } | sort -u)"

if [ "$status" -eq 0 ]; then
    echo "lint-secrets: ok"
fi
exit "$status"
