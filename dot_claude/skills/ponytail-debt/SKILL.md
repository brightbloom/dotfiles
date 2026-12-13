---
name: ponytail-debt
description: >
  List every `TODO:` comment in the repo with its limit and upgrade trigger.
  One-shot report that changes nothing. Use for "ponytail debt", "what did ponytail defer", "list the
  shortcuts", "list the TODOs", /ponytail-debt.
---

Each deliberate shortcut gets a `TODO: <limit>, <upgrade trigger>` comment.
The limit is the largest load or input size at which the shortcut still works. The upgrade
trigger is the condition for replacing the shortcut. Report all
`TODO:` comments in one list, so the user can see which shortcuts need revisiting and when.

## Scan

Grep the repo for comment markers, skipping `.git` and everything the
`.gitignore` files ignore (dependencies, build output, caches, in any stack):

`git grep --no-index --exclude-standard -nE '(#|//|/[*]) ?TODO:'`  (add other comment prefixes if your stack uses them)

If the user passes their own marker word, as in `/ponytail-debt FIXME`, use it in place of `TODO` in the `git grep` pattern.

A `TODO:` after `#`, `//` or `/*` (with an optional space) matches. `TODO:` in
text outside a comment does not.

## Output

One row per marker, grouped by file:

`<file>:<line>, <shortcut>. limit: <limit>. upgrade: <upgrade trigger>.`

For `<shortcut>`, describe the code at the comment in a few words. Take the
limit and upgrade trigger from the text after `TODO:`. If the user
wants an author per row, run `git blame -L<line>,<line>` and append the name.

Append `no-trigger` to the row of a marker that has no upgrade trigger.

End with `<N> markers, <M> with no trigger.` If the scan finds nothing, print `No <marker word> comments.`

## Boundaries

Reads and reports only, changes nothing. To persist it, ask and it writes the
ledger to a file (e.g. `PONYTAIL-DEBT.md`). One-shot.
