#!/usr/bin/env bash
# Copied code: the same lines in two places.
#
# jscpd reads every Rust file under crates/ and reports each run of
# code that is in two places, token for token. This script sorts the
# copies into two kinds and holds each kind to a number of lines:
#
#   shipped   both places are shipped code
#   tests     either place is test code: a crate's `tests` or
#             `examples` folder, a module declared under
#             `#[cfg(test)]` (with the files beneath it), or a
#             `#[cfg(test)] mod … { … }` block in a shipped file
#
# The two numbers below are what is there today. They only go down:
# more copied lines than the number fails, and so does fewer, until
# the number is lowered in the same change. So the number is always
# today's, and raising it is a change to this file, which
# crates/flux-rules/loosened.md must name.
#
# A pair that is two things which happen to read alike is let be
# below, by its two places and with its reason. An entry that fits no
# copy jscpd found fails: the list cannot outlive the code.
#
#   scripts/duplicates.sh
#
#   FLUX_OFFLINE=1            do nothing, and say so: the tool is
#                             fetched with npx, which needs the
#                             network
#   FLUX_DUPLICATES_OUT=<dir> where jscpd's report goes (default: a
#                             new folder under $TMPDIR; never inside
#                             the repository)
#
# Needs Node 22.12 or newer (npx). Nothing is installed: npx fetches
# the version named below into its own cache. About 3 seconds once
# fetched. The version of jscpd is pinned; the packages it is built
# from are whatever npm resolves on the day.
#
# What it cannot see is in docs/architecture-rules.md, "No copied
# code".
set -euo pipefail
cd "$(dirname "$0")/.."

# The tool, at one version.
jscpd=4.3.0

# How small a copy counts: at least this many tokens and this many
# lines. Comments are not compared (`--mode weak`), so a copy under
# a reworded comment is still a copy.
min_tokens=50
min_lines=6

# The most copied lines there may be, and the fewest. A copy's lines
# are counted once, in the first of its two places.
shipped_limit=0
tests_limit=163

# Pairs let be: `<file>:<first line>-<last line>` twice, as this
# script prints them, each with its reason above it.
excepted=(
    # Two files' formats that share a rule today. The first reads
    # Flux's own history file, which `Entry::written` beside it
    # defines; the second reads fish's, which fish defines. Each
    # undoes `\n` and `\\`, and either format may change without the
    # other. The two crates have no edge between them, and this is no
    # reason for one.
    'crates/flux-input/src/history/entry.rs:54-74 crates/flux-shell/src/history.rs:221-238'
)

if [ "${FLUX_OFFLINE:-}" = "1" ]; then
    echo "duplicates: FLUX_OFFLINE=1, so copied code was NOT checked" >&2
    exit 0
fi
if ! command -v npx >/dev/null 2>&1; then
    echo "duplicates: npx is not installed (it comes with Node)" >&2
    exit 1
fi
if ! command -v node >/dev/null 2>&1; then
    echo "duplicates: npx is here but node is not: jscpd@$jscpd needs Node 22.12 or newer" >&2
    exit 1
fi
# What jscpd is built from asks for this much.
if ! node -e 'const [a, b] = process.versions.node.split(".").map(Number); process.exit(a > 22 || (a === 22 && b >= 12) ? 0 : 1)'; then
    echo "duplicates: found Node $(node --version 2>&1 || echo "that does not say its version") at $(command -v node): too old, jscpd@$jscpd needs 22.12 or newer" >&2
    exit 1
fi

# The report never goes inside the repository; the folder is made
# only once it is known to be outside.
# shellcheck source=scripts/base.sh
. scripts/base.sh
if ! out="$(flux_out "${FLUX_DUPLICATES_OUT:-$(mktemp -d "${TMPDIR:-/tmp}/flux-duplicates.XXXXXX")}")"; then
    exit 2
fi
# A report left by an earlier run in the same folder is not this
# run's: without it, a jscpd that writes nothing fails below.
rm -f -- "$out/jscpd-report.json" "$out/jscpd.log"

began=$SECONDS
# Every `.rs` file under crates/, named one by one and in one order
# on every machine: which of three copies jscpd pairs, and so what it
# reports, depends on the order it reads them in. No config file is
# read and git's ignore lists are not asked. The two sizes are far
# above any file the rules allow, so none is passed over for its
# size.
files=()
while IFS= read -r file; do
    files+=("$file")
done < <(find crates -name '*.rs' -not -path '*/mutants.out*/*' | LC_ALL=C sort)
if ! npx --yes "jscpd@$jscpd" \
    --format rust --no-gitignore \
    --min-tokens "$min_tokens" --min-lines "$min_lines" --mode weak \
    --max-lines 100000 --max-size 10mb \
    --reporters json --silent --output "$out" "${files[@]}" >"$out/jscpd.log" 2>&1; then
    cat "$out/jscpd.log" >&2
    echo "duplicates: jscpd@$jscpd did not run" >&2
    exit 1
fi
if [ ! -s "$out/jscpd-report.json" ]; then
    cat "$out/jscpd.log" >&2
    echo "duplicates: jscpd@$jscpd left no report in $out" >&2
    exit 1
fi

# Sort the copies, print them and hold them to the numbers. In Node,
# which npx came with: the report is JSON.
status=0
SHIPPED_LIMIT="$shipped_limit" TESTS_LIMIT="$tests_limit" \
    node - "$out/jscpd-report.json" "${excepted[@]}" <<'EOF' || status=$?
const fs = require('node:fs');
const path = require('node:path');

const [report, ...excepted] = process.argv.slice(2);
const limits = { shipped: Number(process.env.SHIPPED_LIMIT), tests: Number(process.env.TESTS_LIMIT) };
const { duplicates, statistics } = JSON.parse(fs.readFileSync(report, 'utf8'));

// Every Rust file under crates/, as lines.
const files = new Map();
const walk = (dir) => {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const name = `${dir}/${entry.name}`;
    if (entry.isDirectory() && !entry.name.startsWith('mutants.out')) walk(name);
    else if (name.endsWith('.rs')) files.set(name, fs.readFileSync(name, 'utf8').split('\n'));
  }
};
walk('crates');
// jscpd passes over a file it cannot read without a word: the
// number it read is the number there is, or nothing was checked.
if (!Array.isArray(duplicates) || statistics.total.sources !== files.size) {
  console.error(`duplicates: jscpd read ${statistics.total.sources} files of ${files.size}`);
  process.exit(1);
}

// Which lines are test code. `#[cfg(test)]` over `mod x;` makes
// x.rs and all beneath it tests; over `mod x {` it makes the block
// tests, to the `}` at the same depth (rustfmt puts it there).
const home = (name) => (/\/(lib|main|mod)\.rs$/.test(name) ? path.dirname(name) : name.slice(0, -3));
const roots = [];
const blocks = new Map();
for (const [name, lines] of files) {
  const found = [];
  for (let at = 0; at + 1 < lines.length; at += 1) {
    const mark = /^(\s*)#\[cfg\(test\)\]$/.exec(lines[at]);
    const mod = mark && /^\s*(?:pub(?:\([a-z]+\))? )?mod (\w+)( \{|;)$/.exec(lines[at + 1]);
    if (!mod) continue;
    if (mod[2] === ';') {
      roots.push(`${home(name)}/${mod[1]}`);
      continue;
    }
    const close = lines.indexOf(`${mark[1]}}`, at + 2);
    if (close < 0) {
      console.error(`duplicates: ${name}:${at + 1}: the test module has no end`);
      process.exit(1);
    }
    found.push([at + 1, close + 1]);
    at = close;
  }
  blocks.set(name, found);
}
const isTest = (name, line) => {
  if (!files.has(name)) {
    console.error(`duplicates: jscpd names ${name}, which is no file under crates/`);
    process.exit(1);
  }
  return (
    /^crates\/[^/]+\/(tests|examples)\//.test(name) ||
    roots.some((root) => name === `${root}.rs` || name.startsWith(`${root}/`)) ||
    blocks.get(name).some(([from, to]) => from <= line && line <= to)
  );
};

const place = (side) => `${side.name}:${side.start}-${side.end}`;
const copies = duplicates
  .map((copy) => ({
    lines: copy.lines,
    places: [place(copy.firstFile), place(copy.secondFile)],
    kind: isTest(copy.firstFile.name, copy.firstFile.start) || isTest(copy.secondFile.name, copy.secondFile.start) ? 'tests' : 'shipped',
  }))
  .sort((a, b) => b.lines - a.lines || a.places.join().localeCompare(b.places.join()));

let failed = false;
const used = new Set();
const letBe = (copy) => {
  const entry = excepted.find((entry) => {
    const [one, other] = entry.split(' ');
    return (copy.places[0] === one && copy.places[1] === other) || (copy.places[0] === other && copy.places[1] === one);
  });
  if (entry) used.add(entry);
  return entry !== undefined;
};
for (const kind of ['shipped', 'tests']) {
  const mine = copies.filter((copy) => copy.kind === kind);
  const counted = mine.filter((copy) => !letBe(copy));
  const total = counted.reduce((sum, copy) => sum + copy.lines, 0);
  const limit = limits[kind];
  console.log(`\n== copied code, ${kind}: ${total} lines in ${counted.length} copies (the number is ${limit})`);
  for (const copy of mine) {
    const note = counted.includes(copy) ? '' : '   (let be, by name)';
    console.log(`${String(copy.lines).padStart(4)} lines  ${copy.places[0]}  ==  ${copy.places[1]}${note}`);
  }
  if (total > limit) {
    console.error(`duplicates: ${kind}: ${total} copied lines, over the ${limit} allowed. Make each new copy one thing.`);
    failed = true;
  } else if (total < limit) {
    console.error(`duplicates: ${kind}: ${total} copied lines, under the ${limit} written. Lower ${kind}_limit to ${total} in scripts/duplicates.sh, in this change.`);
    failed = true;
  }
}
for (const entry of excepted.filter((entry) => !used.has(entry))) {
  console.error(`duplicates: let be by name, but jscpd finds no such copy; fix the entry or take it off the list: ${entry}`);
  failed = true;
}
process.exit(failed ? 1 : 0);
EOF

echo "duplicates: took $((SECONDS - began)) s; jscpd's report is in $out"
if [ "$status" -ne 0 ]; then
    exit 1
fi
printf '\nduplicates: passed\n'
