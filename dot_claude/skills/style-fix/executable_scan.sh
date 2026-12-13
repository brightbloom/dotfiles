#!/usr/bin/env bash
# Grep sweep for the style-fix catalogue in ~/.claude/skills/style-fix/SKILL.md.
# Run once against the full target set before editing, so every pattern gets
# checked across all files before the first fix. Not exhaustive - patterns
# 1, 2, 3, 9, 11, and 12 (failure framing, coined metaphors, rhetorical clefts,
# comment density, accreted justification, backloaded clauses) need a human
# read, not a grep. The pattern 16 grep finds the common verbless tails only.
#
# Usage: scan.sh <file-or-dir> [more files/dirs...]
# With no args, scans the current directory's tracked files.

set -euo pipefail

if [ "$#" -eq 0 ]; then
    targets=(.)
else
    targets=("$@")
fi

# Only text-ish files, skip target/build dirs. An array, so paths with spaces stay whole.
FILES=()
while IFS= read -r f; do
    FILES+=("$f")
done < <(find "${targets[@]}" \
    -type f \( -name '*.md' -o -name '*.rs' -o -name '*.toml' -o -name '*.py' -o -name '*.html' \) \
    -not -path '*/target/*' -not -path '*/node_modules/*' -not -path '*/.git/*' 2>/dev/null)

if [ "${#FILES[@]}" -eq 0 ]; then
    echo "No matching files under: ${targets[*]}"
    exit 0
fi

# Markdown files among the targets, for the prose-only checks
MD_FILES=()
for f in "${FILES[@]}"; do
    case "$f" in *.md) MD_FILES+=("$f") ;; esac
done

section() { printf '\n\033[1m=== %s ===\033[0m\n' "$1"; }
# grep reads stdin when it has no file arguments, so every grep here gets /dev/null as stdin and
# a non-empty file list
hit() { grep -HnE -e "$1" "${FILES[@]}" </dev/null 2>/dev/null || true; }

section "P4/P5 possessive-responsibility ('X is Y's job/concern/business/principle')"
hit "\b(is|was)( the| a)? [a-zA-Z]+'s (job|concern|business|problem|principle|responsibility) to\b|\bis a \`?[A-Za-z_]+\`? concern\b"

section "P3 rhetorical significance dressed as casual voice ('the one to get right', 'the case to watch', 'worth recording/noting')"
hit "\bis the (one|case|part|thing) to (get right|watch|remember)\b|\bworth (noting|recording|remembering)\b|\bthe (real|key|hard) (problem|part|question|insight)\b|\bwhat makes\b|\bthe point is\b|\bthe take-?away\b"

section "P6 colon joining statements (colon followed by lowercase word, in prose/doc-comments)"
hit "^\s*(///|//!).*: [a-z]"
if [ "${#MD_FILES[@]}" -gt 0 ]; then
    grep -HnE ': [a-z]' "${MD_FILES[@]}" </dev/null 2>/dev/null \
        | grep -vE '```|^[^:]+:[0-9]+:\s*-\s|^[^:]+:[0-9]+:\s*[0-9]+\.\s' || true
fi

section "P7 semicolon-joined clauses in comments/prose"
hit "^\s*(///|//!|//).*; [a-z]"

section "P8 emdashes"
hit '—'
hit '--'

section "P2/P5 coined metaphors, role assignment, anthropomorphism"
hit "\bowns\b|the spine\b|is the pump\b|is the gatekeeper\b|\blistens\b|\brefuses\b|silently ignor|\bcomplains\b|\bspeaks (one|a) medium\b"

section "P2 role-assignment verbs on data types ('carries', 'holds', 'contains' in doc comments)"
hit "^\s*(///|//!).*\b(carries|carrying|holds|holding|contains|containing)\b"

section "P10 possessive-prefix field docs ('This variant's', 'This field's')"
hit "^\s*(///|//!).*\bThis (variant|field|entry|struct|enum|type)'s\b"

section "P10 caller-describing doc comments ('a host', 'the host', 'the target', 'a caller' + verb)"
hit "^\s*(///|//!).*\b(a|the|A|The) (host|target|caller|consumer|reader|user) (uses|calls|reads|derives|receives|extracts|plots|renders|sends|emits|writes|passes|places|decodes|encodes)\b"
hit "^\s*(///|//!).*\b[Rr]eturned by\b"

section "P5 anthropomorphism in doc comments (type/trait as subject of action verb)"
hit "^\s*(///|//!).*\b(finds|reports|yields|produces|discovers|detects|watches|sees|knows|decides|chooses|picks|refuses|accepts|rejects|speaks|listens|names|tells|asks)\b"
hit "^\s*(///|//!|//).*\breporting\b"

section "P12 buried-concept fragments (doc comments opening with possessive before the concept)"
hit "^\s*(///|//!).*\b(A|An|The|One|Each) [a-zA-Z]+'s [a-z]+ (of|from|for|in|on|at|to|with)\b"

section "P4 vague/borrowed-register words"
hit "\b(leverag(e|ing)|robust|powerful|seamless|cutting-edge|hardwired|thin wrapper|golden fixtures?|natural extension|\bpolish(es|ed|ing)?\b|\bcheap\b|\bships\b|surfaced)\b"

section "P15 overused 'every' (default to 'all' or a plural, keep 'every' for per-item or per-interval)"
hit "\b[Ee]very\b"

section "P16 verbless tails (', with ...', 'followed by', trailing participles, clause-level 'which', 'once ...ed')"
hit ", with |\bfollowed by\b|, which (is|are|was|were|makes|means|keeps|lets)\b|, ([a-z]+ed|drawn|shown|written|given|made|kept|built|sent|taken|seen|known|set|put) (as|in|by|from|with|on)\b|\bonce [a-z]+ed\b"

section "P22 'you' as subject (almost always a flag; keep only in instructions where the reader is the actor)"
hit "\b[Yy]ou(r|rs|'re|'ll)?\b"

section "P20 excess 'the' (coordinated 'the X and the Y', and lines with three or more 'the')"
hit "\b[Tt]he [a-z][a-z-]*( [a-z][a-z-]*)?,? (and|or) the\b"
hit "(\b[Tt]he\b.*){3,}"

section "Stale API references - grep manually for your project's superseded shapes"
echo "(edit this script's project-specific section, or grep ad hoc, e.g.:"
echo " grep -rn 'values(' <files>"
echo " grep -rn 'TimeUnit' <files> )"

section "Done"
echo "Patterns 1 (failure framing), 2/3 (metaphors/clefts beyond the greps above),"
echo "5/10 (anthropomorphism/callers beyond the greps above), 9 (comment density),"
echo "11 (accreted justification), 12 (backloaded clauses beyond the"
echo "buried-concept grep above), 16 (verbless tails beyond the grep above), and"
echo "20 (excess 'the' beyond the greps above) need a manual read."
echo "Re-run this script after fixes to confirm each section is empty."
