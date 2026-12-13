---
name: style-fix
description: Find and fix writing-style violations in prose, comments, docstrings, and diagram labels, against the style guide in ~/.claude/CLAUDE.md. Use when asked to style-check or style-fix text, when reviewing written output before delivering it, or after drafting docs, READMEs, PR descriptions, doc comments, or Mermaid labels. Operates on given text, named files, or the git diff.
allowed-tools:
  - Read
  - Write
  - Edit
  - Bash
  - Grep
  - Glob
---

# style-fix

Apply the writing style guide in `~/.claude/CLAUDE.md` to text until no violations remain.

Run this in two sequential subagents. The audit and fix phases are separated so the
auditor cannot skip ahead to editing, and the fixer has an explicit violation list to
work from rather than its own judgment about what is "fine."

**Phase 0: Diataxis pass (documents only).** For a doc page, README, guide, or other
standalone document, run the `diataxis` skill on it before the style audit. Skip this phase
for doc comments, commit messages, PR descriptions, and diagram labels.

- Ask the user which Diataxis type (tutorial, how-to guide, reference, or explanation)
  applies to each file or kind of file, unless they already said so in this conversation.
  Don't classify the page yourself. You can say which type the compass suggests when you ask.
  Include this table and brief in the question:

  ```markdown
  |               | Study (learning) | Work (doing a task) |
  | ------------- | ---------------- | ------------------- |
  | **Action**    | Tutorial         | How-to guide        |
  | **Cognition** | Explanation      | Reference           |

  - **Tutorial** - a guided lesson that takes a newcomer to a working result. Minimal explanation, no choices.
  - **How-to guide** - steps toward one goal for a reader who already knows the basics.
  - **Reference** - facts about the machinery (API, config, registers), structured like the product. No instructions or opinions.
  - **Explanation** - why things are the way they are: motivation, design decisions, alternatives. No steps.
  ```
- Check each section against that type. Mark sections that belong to another type, such as
  setup steps on an explanation page or design rationale in a reference. Keep each one short
  and link to the page where it belongs, or move it.
- Check the opening sentence and any index or summary entry for the page. They state what
  the reader gets from the page. An argument against an alternative goes later, as an
  alternatives section on an explanation page (P21).

Fix structure here, before the style audit, because the audit reviews sentences and a
restructure rewrites them. Pass the page type to the auditor in its prompt.

**Phase 1: Audit.** Launch a subagent (Sonnet 5) with the prompt:

> The target is a <tutorial | how-to guide | reference | explanation> page (omit for
> non-documents). Read `~/.claude/CLAUDE.md` and `~/.claude/skills/style-fix/SKILL.md`. Run
> `~/.claude/skills/style-fix/scan.sh <target>`. Then do the manual-read passes
> from SKILL.md step 3, file by file: for each file, Read it, list every doc
> comment and prose sentence (line number + first few words). Do the
> first-reader pass (step 3c) on each item, then check each against every
> manual-read pattern, and write the verdict. The pattern list is not
> exhaustive. A sentence that breaks any rule in CLAUDE.md is a violation even
> when no numbered pattern matches it. Check framing (P21) as well as form. A
> sentence can be grammatical and still describe the wrong thing. **Do not edit any files.** Your only
> output is the violation list: file, line, text, pattern or CLAUDE.md rule,
> suggested fix. Borderline and low-confidence hits are violations, so list
> them with a fix like any other. Check each suggested fix against the
> catalogue before listing it. If a file is clean, list 3 sentences you
> checked to prove it, with the first-reader verdict for each.

**Phase 2: Fix.** Take the auditor's violation list and apply each fix with the
Edit tool. **If a hit is borderline, fix it.** Don't leave wording in place because the
auditor marked it low confidence or "skip if you read it as fine". A rewrite of a borderline
sentence costs one edit, and a missed violation stays in the text.

**Suggested fixes are drafts, not approved text.** Before applying one, check it against
the catalogue and the first-reader pass yourself. Auditor fixes often swap one violation for
another (`draws it with an icon` becomes `renders it as a box that has an icon`, which is
still P18). If a fix deletes a clause, apply the P19 check first. After applying the list,
do your own manual read of all changed sentences. Do not rely on the next audit to catch
your edits.

Then re-run the scan script to confirm the greppable patterns are clean. Run `./check.sh`
(or the repo's equivalent) to verify the build.

**Phase 3: Re-audit.** Launch the audit subagent again on the changed files. If
it finds new violations (fixes often introduce them), apply those and re-audit.
Repeat until the audit returns zero violations. Edits you make after the last audit need
another audit. Don't self-check them and stop.

Keep a settled list across rounds: findings you rejected and wording you chose over an
auditor suggestion, each with a one-line reason. Pass it to every later audit and tell the
auditor that re-raising an item on it is not a violation. Without it, later rounds reverse
earlier fixes ("the image below" becomes "the image after the code block" and back). When a
round returns only items you reject with a stated reason, the loop is done. Report those
rejections to the user.

**A settled entry covers one decision, not the sentence.** Quote only the phrase that was
decided (`"have no file ID" replaces "have neither"`), and tell the auditor to check the rest
of the sentence in full. Settling a whole sentence leaves its other faults unreviewed. Word the reason
as a fact about that phrase, not as a rule ("the live view is not to be the subject of an
action verb" turns into a new rule, and the auditor applies it to other sentences). Never
add your own newest edit to the settled list. Only items an auditor has already reviewed and
you rejected belong there.

**Settle form, never framing.** You can settle a form choice, such as a colon that matches
the sibling bullets. Whether a sentence describes the content or argues against an
alternative stays open in every round. Matching the neighbors is not a reason for a framing
choice.

## Scope

Given no target, read the git diff:

```sh
git diff HEAD -- '*.md' '*.rs' '*.py' '*.html' '*.toml'
```

Given a target, use it (pasted text, named files, or a path glob). Check **all** prose the
target includes:

- Markdown body text, headings, table cells, list items
- Doc comments (`///`, `//!`, `"""`) and inline comments
- Mermaid and other diagram node labels, edge labels, and subgraph titles, including both
  halves of a `<b>Name</b><br><i>gloss</i>` label
- HTML text nodes, `<dt>`/`<dd>` pairs, figure captions
- Commit messages and PR descriptions when given

### In source files, fix the words wherever they appear

Code the project authored is in scope in full, not only its comments. A metaphor reads the
same in a test name as in a doc comment, so fix both:

- Doc comments (`///`, `//!`, `"""`) and inline comments
- Test and function names: `every_timebase_crosses_the_wire` becomes
  `every_timebase_serializes`
- `panic!`, `assert!`, and `expect` messages
- Log and error message literals, and `Display` and `Debug` text
- Variable and field names whose wording has the fault

Rename with a tool where one exists, or a scoped search and replace, and build afterwards.

Leave alone only what something outside the project depends on:

- A public API name a downstream crate calls, unless the caller asks for the rename
- A string an external test, log parser, or fixture matches on
- Wire-format or serialized field names, which changing breaks compatibility
- Third-party or vendored code
- In-code section markers (`// SETUP`) in teaching examples, where they provide
  structure rather than prose

When a rename would cross one of those boundaries, report it rather than making it.

## Procedure

1. Read `~/.claude/CLAUDE.md` in full. It is the authority. This file is a checklist of
   patterns that recur, not a replacement.
2. Run `scan.sh` (alongside this file) over the target set first:

   ```sh
   ~/.claude/skills/style-fix/scan.sh <files-or-dirs>
   ```

   It greps for the mechanically-detectable patterns (4, 5, 6, 7, 8, the P3
   significance-in-casual-dress phrasings, and the common P20 shapes) in one pass across every target, so you see every
   hit before fixing any of them instead of finding copies one file at a time. It reports
   false positives too (a colon before a real list, "ships" in a sentence that turns out
   fine), so triage each hit rather than trusting the absence of output for those sections.
   Patterns 1, 2, 3 beyond its grep, 9, 11, 12, and 16 and 20 beyond their greps need the
   manual-read passes below. The
   script says so at the end of its output. Add project-specific stale-API greps (old method
   names, retired enum variants) as one-off `grep -rn` calls alongside it, not by editing the
   script per run.

3. **Manual-read passes (file by file, not from memory).** After fixing all grep hits, do
   one pass per target file. For each file:

   a. **Read the file** with the Read tool. Do not work from what you remember from an
      earlier read. The file may have changed, and memory skips lines.
   b. **List every doc comment and prose paragraph** you will check. Write them out (line
      number and first few words) so you have an explicit checklist.
   c. **First-reader pass.** Before the pattern checks, read each item as someone who has
      never seen the project. Answer three questions for each and write the answers down:
      - What does this sentence tell me that the surrounding text, example, or rendered
        output does not? If nothing, it is P18.
      - Is there a term here I can't picture without looking it up or guessing? If so, it
        is P17.
      - Does the sentence say why it is there, or is it a bare fact with no stated
        consequence for the reader? A bare fact is P19 if an edit removed its reason, and
        P18 if it never had one.
   d. **Check each item against every pattern below**, one pattern at a time. For each
      pattern, go through the whole checklist. Write the verdict next to each item. A blank
      verdict means you skipped it. The patterns are recurring cases, not the full rule
      set. CLAUDE.md is the authority, so a sentence that breaks a CLAUDE.md rule is a
      violation even when no pattern matches.
   e. **Collect violations** from all patterns into one list for this file before editing.

   Do not batch multiple files into one mental pass. Read one file, check it, list findings,
   then move to the next. The patterns to check:

   - **P1 (failure framing).** Does this sentence describe what went wrong ("the host could
     not keep up and discarded input") or what the condition IS ("host input buffer
     overflow")? Error variant docs describe conditions, not narratives of what failed.
   - **P2 (coined metaphors / role assignment).** Does this sentence give a component an
     identity ("the pump", "pairing X with Y") or use "carries", "holds", "contains",
     "carry" on anything? Check every verb on a data type or component. Also check error
     message strings and `panic!`/`expect` messages.
   - **P5 (anthropomorphism, beyond grep).** The grep catches "listens", "refuses", etc.,
     but most anthropomorphism uses ordinary verbs. For each doc comment, identify the
     grammatical subject. If the subject is a type, trait, enum, attribute, or hardware
     peripheral and the verb is an action ("finds", "determines", "names", "defines",
     "recognizes", "produces", "yields", "reporting"), that is P5. Rewrite so the subject
     is the code, the implementor, or the programmer, or restructure as a noun phrase.
   - **P3 (significance claims).** Does this sentence assert something is important, the
     key part, or worth noting, instead of stating the concrete reason?
   - **P10 (comment the item, not its callers).** Does this doc comment describe what a
     caller, host, or target does with this item? "A host uses to render it", "how a host
     derives a time axis", "Returned by `Encode::encode`", "this macro recognizes" all
     describe callers. The doc should say what the item IS, not who uses it or what they do
     with it.
   - **P9 (density).** Does this comment have more lines than its neighbors? Read the
     surrounding comments and match their density.
   - **P11 (accreted justification).** Is any fact stated twice across sections? Does any
     sentence defend a choice that is already obvious from the code? Before you cut, do the
     P19 check.
   - **P17 (abstract stand-ins and undefined terms).** Does a noun phrase name a category
     ("type marker", "the script", "the config") where the text could show the concrete
     thing (`[!NOTE]`, `theme/office-embed.js`, `book.toml`)? Is any term used without
     being defined or shown? Does the verb fit its object ("renders the syntax", when the
     renderer renders the markdown)? Does the sentence refer to part of a nearby code
     block by role ("the key", "the value", "the first line", "the argument") without
     quoting it? A known term like "key" still counts, so quote the token. Is a qualifier
     loose where an exact form exists ("path from the site root" when it means a path
     that starts with `/`)? For each example in the text, does it come from the source
     material or the project (real operations, real use), or was it invented to dramatize a
     point ("a GUI, a logging task and a control loop")? An invented example is a P17 hit.
     Replace it with a real operation or state the property plainly.
     Exemption: a summary sentence (page or section opening) whose terms the following
     content makes concrete is not a P17 hit. Don't fix a summary by listing the specifics
     in it. That duplicates the section and turns the summary into a list.
   - **P18 (restating what the reader sees).** Does the sentence describe a code block,
     rendered example, or figure right next to it? Does it list appearance or contents
     ("a box with an icon, a title, and a colored border") instead of saying what the thing
     is for?
   - **P19 (cuts that remove the information).** For each clause you or the auditor
     deleted, what information did it give? If nothing else in the text says it, the cut
     is wrong. Rewrite instead. After the cut, does the remaining sentence still say why it
     is there?
   - **P12 (backloaded clauses and buried concepts).** For each doc comment, identify the
     concept (the thing being documented) and check whether it is the first noun phrase.
     Specific sub-patterns to check every comment for:
     - **Possessives before concepts.** "a field's raw value" buries "raw value" behind
       "field's." Fix: "raw value for one field."
     - **Reduced relative clauses.** "Subplot this field is drawn on" drops "that" and
       forces a re-parse. Fix: "Subplot for this field." This includes reduced passives
       ("edits made in Excel", "tasks referenced by its formula", "links named in a
       problem", "headers present in every sheet"). Grep for participle + preposition.
     - **Trailing relative clauses that could be adjectives.** "in the order subplots
       appear" is a reduced "in the order [that] subplots appear [in]." Fix: "in subplot
       display order."
     - **Possessive fragments.** "Every variant's label" puts "variant's" before "label."
       Fix: "Every variant label."
   - **P16 (verbless tails).** Does a sentence complete its clause and then add the real
     information in a phrase with no verb of its own (", with ...", "followed by", a
     trailing participle, a clause-level "which", a dangling participle)? Give the
     information its own verb or a second sentence. Check suggested fixes for this pattern
     too.
   - **P20 (excess "the").** For each "the", ask whether it points at one specific thing the
     reader can already identify. Delete it before generic plurals and mass nouns, and from
     each item of a list ("the pipes, the registers and the triggers"). Delete it and reread
     to test. Check suggested fixes from other patterns for it as well.
   - **P21 (framing and doc type).** Does a summary, label, heading, or opening sentence
     state what the reader gets, or does it argue against an alternative ("instead of",
     "why not", "rather than") or echo the request ("discourage X")? Does each section
     fit the page's Diataxis type (Phase 0)? Steps on an explanation page or rationale in a
     reference is a P21 hit.
   - **P22 ("you" as subject).** "You" is almost always a flag (scan.sh greps it). Does the
     sentence describe what a thing is or does, with the reader shoved in as subject ("you
     write host software and get...")? Make the thing the subject. Keep "you" only in
     instructions where the reader is the actor ("You will need Rust 1.96.0"). Check
     suggested fixes for it too, because "address the reader" rewrites often add it.

4. For each pattern, fix every hit across **all** targets before moving to the next. A fault
   is usually repeated across sibling files, and per-file passes leave the copies behind.
   `rg` the whole target set for the phrasing you just fixed.
5. Rewrite to state the mechanism, then stop.
6. **Re-check loop (mandatory).** After all fixes, re-run the scan script AND redo the full
   manual-read passes (step 3) from scratch on the changed files. Fixes introduce new
   violations (role-assignment verbs, buried concepts, failure framing). If the re-check
   finds anything, fix it and re-check again. Only proceed to step 7 when a full scan + manual
   read finds zero violations. Do not skip this step. Do not report "no violations" without
   having done the re-check.
7. Verify the target still works.

   For code, look for a repo check script first (`check.sh`, `Makefile`, `justfile`, a
   `taskipy` task) and run that, since a bare `cargo test` skips cross-compilation, feature
   permutations, and dependency audits the project's own script covers. Doc comments with
   intra-doc links break `cargo doc`.

   For a document, check the markup instead. Verify tag balance, `subgraph` against `end` counts,
   and that no edit left an unescaped angle bracket inside a diagram block. A broken Mermaid
   graph renders as nothing, so a page that loads is not evidence the diagrams survived.

8. Report counts by pattern, any rename left unmade because it crosses an external
   boundary, and any wording left in place with the reasoning. Do not paste the diff.

## The catalogue

Ordered by how often each appears in practice.

Read the left column only. Right-hand cells are sample rewrites, several of them taken
verbatim from earlier runs, so text that already matches one is correct and needs no edit.
Match against the left column and write your own replacement.

### 1. Failure-mode framing

Describing what goes wrong instead of what is correct.

| Instead of                           | Write                                                    |
| ------------------------------------ | -------------------------------------------------------- |
| `Sink — drops when full`             | `Sink — fixed capacity`                                  |
| `wire, no backpressure`              | name what the medium does                                |
| `Loss: cannot happen`                | `Absent by construction`                                 |
| `a mismatched ELF yields wrong text`              | `decoding needs the ELF of the build that produced it`   |
| `if you use hclk3, sampling breaks`               | `ADC3 is in power domain 3, so its input clock is hclk4` |
| `The host could not keep up and discarded input`   | `Host input buffer overflow`                             |

Ask yourself whether the sentence describes a hazard rather than a mechanism. Rewrite causally.

### 2. Coined metaphors and role assignment

Giving a component a memorable identity instead of describing its behavior. This is the
root habit behind patterns 3, 4, and 5.

| Instead of                             | Write                                        |
| -------------------------------------- | -------------------------------------------- |
| `Traits as the spine`                  | `Traits and their implementors`              |
| `the codec's business`                 | `format set by the codec`                    |
| `X owns Y`                             | say what X does, or where the logic is       |
| `the Session is the pump`              | state what it does each iteration            |
| `index becomes time`                   | `applies the timebase`                       |
| `it carries the struct with it`        | `a raw codec casts that struct's layout`     |
| `all three timebases survive the wire` | `all three serialize and deserialize`        |
| `its wire is a Vec<u8>`                | `encodes into a Vec<u8> instead of a medium` |
| `Holds the identifier and tag`         | name the thing, then explain what the fields mean |
| `Each entry carries a tick count`      | `Per-entry tick count with ...`              |
| `A log line carrying an encoded frame` | `A log line with an encoded frame`           |

Reserve "owns" for literal Rust ownership only.

"Carries", "holds", and "contains" on a data type are the same role-assignment pattern as
"owns". They describe the struct from outside as a container doing something, rather than
defining what it is. A doc comment on a struct should name the concept it represents, then
explain what its fields mean. If the fields already have their own doc comments, the
struct-level doc does not need to list them at all.

A term that is literal in one place is a metaphor in another. "Crosses the wire" is
literal for bytes on a serial link, and coined for a `Vec<u8>` in a unit test where there
is no medium. Check that the mechanism the word names is the one actually running before
leaving it in. Values do not survive, endure, or make it through anything. They are
serialized and deserialized.

### 3. Rhetorical clefts and significance claims

| Instead of                                   | Write                                       |
| -------------------------------------------- | ------------------------------------------- |
| `This is the contract everything implements` | `Every other crate implements these traits` |
| `What makes X and Y one thing`               | state what the type represents              |
| `The key insight:`                           | delete, state the fact                      |
| `This is what makes it modular`              | name the concrete property                  |
| `X is the one to get right`                  | state why X needs settling first            |
| `X is the case to watch`                     | name the concrete failure mode X causes     |
| `has one detail worth recording`             | delete the lead-in, state the detail        |

A significance claim in casual dress is still a significance claim. "The one to get right,"
"worth recording," and "the case to watch" read as in-voice because they're short and
informal, but they assert importance instead of stating why something matters, which is
exactly what this pattern bans. The "casual evaluation is in-voice" exception in CLAUDE.md
covers plain assessments ("fluctuates a lot," "is very useful for debugging"), not claims
of relative importance standing in for a reason. Does the sentence assert that something
is significant, or does it state the significant thing directly? If the next
clause already has the real reason (introduced by "since" or "because"), the significance
lead-in adds nothing and should go.

### 4. Vague or borrowed-register words

Gesturing at a property instead of stating it. Examples: `cheap`, `big step`, `reach`,
`polish`, `ships`, `surfaced`, `natural extension`, `hardwired`, `thin wrapper`,
`golden fixtures`, `robust`, `powerful`, `seamless`, `leveraging`.

`ships` / `shipped` is a common miss because it reads as ordinary engineering shorthand,
not marketing speak. It still gestures ("this exists now / was delivered") instead of
naming the concrete action: `trace-derive shipped in this PR` becomes
`trace-derive is part of this PR`; `the docs that ship with it` becomes `the docs that go
into it`; `a shipped crate` becomes `a crate the library publishes`. Don't wave off a hit
on this word as an obviously-fine engineering usage without rewriting it. Check every one.

Also possessive framing that names an owner instead of a property:

| Instead of                  | Write             |
| --------------------------- | ----------------- |
| `the project's wire format` | `one wire format` |
| `the project's medium`      | `one medium`      |

**"X is Y's job / concern / business / principle" becomes "Y does X".** The construction
assigns responsibility where a verb would name behavior, and it hides which code runs.

| Instead of                                    | Write                                  |
| --------------------------------------------- | -------------------------------------- |
| `Encoding is a codec's job`                   | `The codec encodes`                    |
| `Which field holds it is the codec's concern` | `The codec locates that field`         |
| `the display's organizing principle`          | `the host draws one subplot per group` |

### 5. Anthropomorphized hardware and software

Peripherals and programs do not listen, refuse, silently ignore, complain, or speak.

| Instead of                      | Write                                          |
| ------------------------------- | ---------------------------------------------- |
| `a transport speaks one medium` | `a transport is written against one medium`    |
| `won't reach JEXTSEL`           | `aren't muxed into the injected trigger logic` |
| `keeps the GUI honest`          | say what it checks                             |

### 6. Colons joining statements

A colon is allowed only after a bold list label, or before a code block or list. Every
other colon becomes a plain sentence.

| Instead of                                                 | Write               |
| ---------------------------------------------------------- | ------------------- |
| `A group is not a string: a project implements FieldGroup` | two sentences       |
| `The guiding principle: ...`                               | state the principle |
| `Decided: ...`                                             | state the decision  |

### 7. Semicolon-joined independent clauses

Split into two sentences. `Decoding needs the ELF; a mismatch yields wrong text.` becomes
one sentence stating the requirement.

### 8. Emdashes

Never use them, and do not substitute `--`. Restructure the sentence.

### 9. Density breaks

Match the comment density of the surrounding code. Three lines where every neighbor has
one is a violation even when every sentence is true. Check the neighbors before writing.

### 10. Field and label fragments

Doc comments on fields and constants are fragments. Name the thing and its unit, then stop.
Diagram labels are noun phrases.

| Instead of                                 | Write                        |
| ------------------------------------------ | ---------------------------- |
| `/// This field holds the target voltage.` | `/// Target DC bus voltage.` |
| `/// Used to compute the integral.`        | `/// Integral of Vq (V*s).`  |
| `/// This variant's position among ...`    | `/// Position among ...`     |

Don't open with "This variant's", "This field's", or "This entry's". Drop the possessive
prefix and start with the noun. The reader already knows which field they are looking at.

If extra context is needed, make it a separate sentence rather than a trailing elaboration
clause. `/// Entry index. The host uses it for time-axis placement.` rather than
`/// Entry index this line was emitted at, which is where a host places it on the time
axis.`

A field whose own design needs justifying may have prose. Rationale spanning
several fields goes on the type.

**Type-level doc comments describe purpose, not contents.** A doc comment on a struct or
enum says what the type *is for* and flags caveats or traps for new users. It does not list
the fields, since the reader already sees them. If the fields have their own doc comments,
the type-level doc does not need to mention them at all.

| Instead of                                                    | Write                                              |
| ------------------------------------------------------------- | -------------------------------------------------- |
| `/// Holds the identifier, type, tag, and timebase.`          | say what the struct represents and why it exists    |
| `/// One enum variant this macro traces, with its ...`        | `/// A parsed enum variant for #[derive(...)]. ...` |
| `/// The variants a TraceDataModel's entry type can hold.`    | `/// The full schema for a TraceDataModel entry.`   |

If the doc comment would be equally true for any struct with the same field names, it is
describing layout, not purpose. State what the type means in the domain.

### 11. Accreted justification

After several editing rounds, every statement ends up with a justification and facts repeat
across sections. Reread the whole thing and cut. State each decision once, keep rationale
only where the decision is not obvious.

A common symptom is a section header or `<dt>` label that narrates the document's own
revision history (`Changed`, `Corrected`, `Open`) rather than describing the system.

### 12. Backloaded clauses (noun verbed at the tail)

A clause that ends in a noun pressed into service as a verb, with its real subject and
object both already spent earlier in the sentence, forces the reader to re-parse the
ending: `the frame bytes the header's length names` reads as a dangling noun phrase until
"names" resolves backward as a verb. State the relationship as subject-verb-object in
reading order instead.

| Instead of                                  | Write                                                   |
| ------------------------------------------- | ------------------------------------------------------- |
| `the frame bytes the header's length names` | `the header (8 bytes), then the associated frame bytes` |
| `the entry the index field marks`           | `the entry at that index`                               |
| `the field the tag byte selects`            | `the field selected by the tag byte`                    |

Read the clause once, left to right, without backtracking. If the last word forces a
re-read of an earlier noun to find out what role it plays, rewrite in subject-verb-object
order or split into two clauses.

**Reduced relative clauses.** "A failure a host detected while receiving" drops the "that"
from "a failure that a host detected," forcing the reader to re-parse "a host" as the
subject of a hidden relative clause. These are P12 hits even when the concept leads,
because the verb resolves backward.

| Instead of                                  | Write                                    |
| ------------------------------------------- | ---------------------------------------- |
| `A failure a host detected while receiving` | `Host-detected receive failure`          |
| `The entry the decoder produced`            | `Decoder output entry`                   |
| `edits made in Excel for the web`           | `edits in Excel for the web`             |
| `tasks referenced by its formula`           | `tasks in its formula`                   |
| `Links named in a problem`                  | `Links in a problem`                     |
| `a workbook already used by the team`       | `a workbook that the team already uses`  |
| `Only headers present in every sheet`       | `Only headers that appear in every sheet`|
| `A task tagged with a milestone`            | `A task in a milestone`                  |

**Reduced passive relative clauses are the same pattern.** A past participle phrase
after a noun (`made in`, `named in`, `tagged with`, `referenced by`, `present in`,
`read with`, `routed around`, `used by`) is "that [is/was] + participle" with the
"that is" dropped. Grep every target for ` (made|named|tagged|referenced|present|read|routed|used|drawn|selected|reachable|delivered) (in|with|by|around|on|from) `
and check each hit. Fix by dropping the participle (`edits in Excel`), restoring
"that" (`headers that appear`), or making the verb active with a subject
(`tasks that the platform delivers`). A participle used as a plain adjective
before its noun (`booked story points`) is fine.

**Buried-concept variant (doc comment fragments).** A fragment that opens with a
possessive or prepositional chain before naming the concept is the same pattern in milder
form. The concept should lead.

| Instead of                                   | Write                                  |
| -------------------------------------------- | -------------------------------------- |
| `One field's runtime value from an entry`    | `Runtime value for one entry field`    |
| `A target's compile-time field definition`   | `Compile-time field definition`        |
| `The host's derived time axis`               | `Time-axis derivation for the host`    |
| `the format's entry batch`                   | `entry batch for the format`           |
| `the [Log] frame bytes`                      | `frame bytes for [Log]`                |
| `Every variant's label`                      | `Every variant label`                  |
| `Subplot this field is drawn on`             | `Subplot for this field`               |
| `in the order subplots appear`               | `in subplot display order`             |

### 13. Closed lists implying a closed set

`serial / rtt / tcp` reads as the complete set. When the set is open because a trait allows
more, write `serial, TCP, etc.` and say so once in prose.

In a diagram label there is no prose to attach the caveat to, so include it in the label:
`serial, TCP, etc.` A note under the figure can state the rule once for every label in it.

### 14. Diagram labels

A label has a width budget, and P10's noun-phrase rule and P13's open-set caveat both push
against it. When the correct wording does not fit, work down this order:

1. Shorten to a noun phrase and drop articles.
2. Move the qualifier to a note under the figure, and reference it from every label it
   covers rather than repeating it.
3. Accept the longer label. A wide box beats a label that misstates the mechanism.

Multi-line labels of the form `<b>Name</b><br><i>gloss</i>` need both parts checked. The
italic gloss does the work a doc-comment fragment does, so it is the easiest place to
miss a metaphor, and P10 applies to it.

Edge labels that are syntax fragments (`type Group:`, `M:`, `impl Decode`) are code, not
prose. A trailing colon there is Rust, so P6 does not apply.

In a comparison table, fix the row or column label before the cells. A label naming a
hazard (`Sample loss`) forces every cell in that row into failure framing, so restating the
cells while the axis label stands leaves the frame in place.

### 15. Overused "every"

"Every" is a habit word in generated prose. It stresses each member of a set one at a
time, which reads as emphasis where a plain plural is enough. Default to "all" (or a bare
plural), and keep "every" only where the per-item reading is the point ("every frame",
"every 500 ms").

| Instead of                                  | Write                                  |
| ------------------------------------------- | -------------------------------------- |
| `Every view draws those tasks in red`       | `All views draw those tasks in red`    |
| `tasks from every data sheet`               | `tasks from all data sheets`           |
| `headers that appear in every data sheet`   | `headers that appear in all data sheets` |
| `Every load rebuilds the plan`              | `Each load rebuilds the plan`          |

Check each hit. More than one "every" per paragraph is almost always too many.

### 16. Verbless tails

A sentence completes its clause, then adds the real information in a phrase with no verb
of its own. The main clause is often low-information ("covers one feature"), so the reader
reaches the comma with nothing new and then has to infer how the tail relates to it.
Pattern 10 has the same rule for doc-comment fragments. This one applies to all prose.

The forms to check:

- **Trailing "with"** - `..., with the live view below it`
- **"Followed by"** - `the markdown source followed by the rendered result`
- **Trailing participle** - `..., drawn as stacked outlines`, `..., labeled in order from
  the data list`
- **Clause-level "which"** - `..., which is the convention for reserved bits`, where
  "which" refers to the whole clause before it, not to a noun
- **Dangling participle** - `drag to pan once zoomed in`, where nothing in the sentence is
  the thing being zoomed

| Instead of                                                                  | Write                                                                       |
| --------------------------------------------------------------------------- | --------------------------------------------------------------------------- |
| `Each page covers one feature, with the markdown source followed by the rendered result.` | `Each page shows the markdown for one feature, then how it looks on this site.` |
| `The page shows the file name as the link text, with the live view below it.` | `The link text is the file name.`                                         |
| `type: 1 shades it gray, which is the convention for reserved bits`         | `Use type: 1 (gray) for reserved fields.`                                   |
| `number of identical words, drawn as stacked outlines`                      | `repeat count for a row of identical words. The script draws stacked outlines behind the row.` |
| `drag to pan once zoomed in`                                                | `After you zoom in, drag the image to pan.`                                 |

Give the information its own verb, or move it to a second sentence. Check the rewrite
against this pattern too, since the first rewrite of a trailing participle is often a
trailing "with".

"With" as a plain modifier inside the clause (`a list item with only the link`) is fine. So
is a "so" or "because" clause with its own subject and verb (`..., so the table width stays
the same`).

### 17. Abstract stand-ins and undefined terms

A category name in place of the concrete thing, or a term the reader has to guess at.
CLAUDE.md asks for concrete references and for terms to be defined inline on first use.
A coined label like "type marker" fails both rules.

| Instead of                                            | Write                                                  |
| ----------------------------------------------------- | ------------------------------------------------------ |
| `a blockquote whose first line is a type marker`      | `a blockquote that starts with a marker such as [!NOTE]` |
| `the script needs a file ID` (script never named)     | name the file, or make the link the subject            |
| `GitHub renders the same syntax`                      | `GitHub also renders callouts`                         |
| `The key is the old path from the site root.` (next to a TOML example) | ``The key (`/features/moved-page.html`) is the old path, starting with `/`.`` |

A part of an adjacent example named by role ("the key", "the value", "the second
argument") makes the reader map the word back to the code. Quote the token. This applies
even when the role word is a standard term, because the reader still has to find which
token it means. Loose qualifiers ("from the site root", "near the top", "the usual way")
are the same fault when an exact form exists.

Check that each verb fits its object. Renderers render documents and elements, not
syntax. Parsers read syntax.

### 18. Restating what the reader already sees

Prose next to a code block, rendered example, or figure that describes it. The type-doc
rule in pattern 10 (purpose, not contents) applies to prose too. A sentence that lists
appearance or contents ("a box that has an icon, a title, and a colored border") adds
nothing when the rendered result is a few lines below.

Ask what the sentence tells the reader that the example does not. If nothing, cut it. If it
states what the thing is for or a constraint the example does not show, keep that part.

### 19. Cuts that remove the information

Cutting for P11 or P16 can delete the only clause that told the reader anything. Before
deleting a clause, name the information it gives and find where else the text says it. If
nowhere, rewrite the clause instead of deleting it.

| Before                                                                       | Bad cut                            | Fix                                                                      |
| ---------------------------------------------------------------------------- | ---------------------------------- | ------------------------------------------------------------------------ |
| `GitHub renders the same syntax, so you also see callouts when you read the file on GitHub.` | `GitHub renders the same syntax.` | `mdbook and GitHub render callouts the same way, so they also appear when you read the file on GitHub.` |

After a cut, reread what is left. A bare fact with no stated consequence for the reader
means the cut removed the reason.

### 20. Excess definite articles

"The" belongs before one specific thing the reader can already identify: something named
earlier, or the only one in context ("the device" in a method of a device type, "the `addr`
argument"). Before a generic plural, a mass noun, or each item of a list, it adds a word that
points at nothing, and the sentence reads heavier than the fact it states.

| Instead of                                                        | Write                                                      |
| ----------------------------------------------------------------- | ---------------------------------------------------------- |
| `See WireReg for the generated items and the build-time checks.`  | `See WireReg for generated items and build-time checks.`   |
| `Reads the values of the wire-outs from the host copy`            | `Reads wire-out values from the host copy`                 |
| `Supports the pipes, the registers and the triggers`              | `Supports pipes, registers and triggers`                   |
| `Lists the errors, the warnings and the checks`                   | `Lists errors, warnings and checks`                        |

Test each "the" by deleting it and rereading. If the sentence still says which thing it means,
the article was excess. Keep it where the sentence would otherwise mean any instance and the
text means one ("closes the device", "the first connected device"). A list with "the" on
every item almost never needs any of them.

Check suggested fixes for this pattern too. A rewrite for another pattern often keeps the
articles of the sentence it replaces ("the generated accessors and the compile-time checks").

### 21. Framing and doc type

A sentence can pass every form check and still describe the wrong thing. The most common
case is task framing. The request that produced the text ("discourage the raw library",
"steer people to X") ends up in the summary, so the text argues a position where it should
describe the content.

| Instead of                                                                  | Write                                                                                   |
| --------------------------------------------------------------------------- | --------------------------------------------------------------------------------------- |
| `FrontPanel from Rust: and why to use it instead of the C library`          | `FrontPanel from Rust: safe, idiomatic abstractions for FrontPanel-compatible FPGAs`   |
| `**Use api, not bindings.**` as the opening, before any content             | the advantages first, then a closing `What about bindings?` section                    |
| `Why not the raw library` as the first H2                                   | `What api gives you`                                                                    |

Index entries, summaries, and opening sentences state the capability. The case against an
alternative goes in the body, once. On an explanation page it goes in an alternatives section
after the main content. A how-to or reference page leaves it out and links to the
explanation.

Also check that each section fits the page's Diataxis type. An explanation page explains
why. Setup steps on it stay short and link to the full how-to. A reference page lists facts
and has no rationale or recommendations.

## What not to change

- Technical context (register names, constraints, signal mappings, errata notes, section
  citations, pin names, file paths, line numbers). Preserve all of it.
- Casual evaluation. "It is very useful for debugging" and "fluctuates a lot" are in voice.
- First person in planning and process docs.
- Opening a sentence with So, But, Because, or Although.
- Stream-of-consciousness in planning docs. Do not over-organize them.
- Plain statements of incompleteness (TODO, needs tuning, left for later).
- The rest of a sentence around a grammar bug. A duplicated or missing word ("via GPIO `X`
  GPIO", "can complete the reach the end") is a grammar bug, not a style violation. Fix only
  the broken part and keep the rest of the sentence as written. Don't use a grammar fix as
  cover to also rephrase the clause for tone. This does not exempt a sentence from the
  first-reader pass or from CLAUDE.md rules that no numbered pattern covers.

## Self-check before reporting

Read the changed prose once more against these questions:

1. Does any sentence describe a hazard where it could describe a mechanism?
2. Does any label assign a role instead of naming a behavior?
3. Did a replacement sentence add justification the original did not have?
4. Does any domain term describe something other than the mechanism it names? A phrase
   borrowed from a neighbouring sentence where it was literal reads as in-voice and is
   easy to miss on reread.
5. Does any sentence assert something is important, noteworthy, or "the one to watch"
   instead of just stating the concrete reason? Casual phrasing around a significance claim
   does not make it not a significance claim.
6. Did you dismiss a grep hit as "obviously fine engineering usage" (`ships`, `hardwired`,
   `owns`) without actually rewriting it? Vague-register words are misses precisely because
   they sound normal in context.
7. Can any clause be read once, left to right, without backtracking to re-parse a noun
   near the end as a verb (`the bytes the header's length names`)?
8. For every edit that started from a grammar bug rather than a catalogue hit, does the
   fixed sentence still read as close as possible to the original phrasing? A rewrite that
   changes tone or structure beyond the broken word is an unrequested rephrase, and it is
   easy to end up making the sentence worse, not better.
9. Does any sentence put its real information in a tail with no verb of its own (", with
   ...", "followed by", a trailing participle, a clause-level "which")?

10. Does any sentence use a category name, undefined term, or role word ("the key", "the
    value") where it could quote the concrete thing (`[!NOTE]`, a file path, the actual
    key)?
11. Does any sentence describe an example, figure, or rendered output that is right next to
    it?
12. For each clause you deleted, is the information it gave still somewhere in the text?
13. Did you apply an auditor's suggested fix without checking it against the catalogue?
14. Does any "the" stand before a generic plural, a mass noun, or each item of a list?
15. Does any summary, label, or opening sentence argue against an alternative or echo the
    request, where it could state what the reader gets? Does any section belong to a
    different Diataxis type than the page?

16. Does any sentence make "you" the subject of a description, or does any summary list
    specifics that the section below already gives?

A yes to 1-6, 9, 10, 11, 13, 14, 15 or 16, or a no to 7, 8 or 12, means another pass.
