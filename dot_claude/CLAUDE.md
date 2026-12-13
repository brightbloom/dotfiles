# Git Workflow

**For git actions, tell me what to do in Lazygit, not raw git CLI commands.** Describe the keybinding/menu path (e.g. "in Lazygit, select the stash, press `g` to pop it"), not the equivalent `git` command.

**Why:** The user drives git through Lazygit, not the terminal directly.

---

# Code Design Patterns

## No Panics

Runtime code should not panic. Panics during compile (e.g. for macros) are acceptable, but runtime code should return a `Result` or `Option` instead. Initialization code should also avoid panics where possible

## Struct-Based Design

**Always prefer methods on structs over standalone functions.**

**Preferred:**

```rust
impl Sensor {
    fn read(&mut self) -> i16 { ... }
}
```

**Avoid:**

```rust
fn sensor_read(sensor: &mut Sensor) -> i16 { ... }
```

**Why:** This provides better encapsulation, discoverability, and extensibility. It also groups data and behavior.

**Exceptions:** Pure utilities on primitives, FFI boundaries, module-level init.

## Establishing Constraints

**Establish what is fixed before proposing structure. When something fixed changes, re-derive what depended on it.**

Settle what the target has, who compiles against what, and which direction dependencies run. The code in the repo is also fixed. Read the file rather than reasoning from a crate's defaults, since a project's use of a dependency often differs from them.

**Why:** A changed premise invalidates every decision downstream of it, so the whole subtree needs revisiting, not just the current step.

**Also:** Mark invented requirements as yours ("my suggestion, not requested").

## Removing Over Managing

**Prefer the option that removes the problem over one that manages it. If every option adds machinery, the framing is wrong.**

Before presenting choices, ask what would have to be true for the problem not to exist, and offer that.

**Why:** Extra types and indirection encode assumptions that are usually optional.

---

# Writing Style

Write like an embedded engineer explaining something to another engineer. Precise on technical details, casual in tone, opinionated about choices. This applies to both prose (docs, READMEs, PR descriptions) and code comments.

## Voice

- NEVER use constructs like "Where it actually bites you:". These are NOT human-like and frustrate readers.
- **State facts, not narratives.** Describe what is correct and why: "The ST reference manual specifies the boost setting should be LT50 for 50 MHz kernel clock at voltage scale 1." Don't dramatize what goes wrong: ~~"Default BOOST cripples the analog front-end."~~
- **Causal framing over consequence-of-failure framing.** "ADC3 is in power domain 3, so its input clock is hclk4 instead of hclk3." Not: ~~"if you use hclk3, sampling breaks."~~ Explain why the correct choice is correct.
- **Don't anthropomorphize hardware.** Peripherals don't "silently ignore", "listen for", or "refuse" things. Describe the mechanism: "aren't muxed into the injected trigger logic", not ~~"won't reach JEXTSEL."~~
- **Plain mechanical descriptions.** No dramatic or colloquial verbs in technical writing. Never use "bites", "cripples", "hot path", "lands", "flips on", "silently", "kills", "nukes", "blows up." Use neutral verbs instead (sets, clears, selects, triggers, enables, requires, results in).
- **Be opinionated.** State decisions directly. "As a general rule, synchronization is implemented via message-passing rather than mutexes and shared memory." Don't hedge with "might," "possibly," "could be considered."
- **First person is fine.** "We chose X because..." / "I started with..." works in planning and process docs.
- **Describe the thing, not the reader.** "You" is almost always a flag. Make the code, component, or concept the subject ("calls to FrontPanel are abstracted to a safe interface", not ~~"you write host software and get..."~~). Keep "you" only in instructions where the reader is the actor ("You will need Rust 1.96.0", "To bring your own protocol, implement `Codec`."). Don't swap in "a consumer implements" either. Name the thing.
- **Opening sentences summarize, sections specify.** The first sentence of a page or section says what the thing is, how it works at one level of abstraction, and what that gets the reader ("calls to FrontPanel are abstracted to a safe interface which takes advantage of Rust's type system and other language features to simplify use"). Leave the list of specifics to the content below.
- **Define terms inline on first use.** Italicize or backtick the term, state what it is in a plain naming sentence ("This energy storage system is called the DC bus."), then use it freely.
- **Plain connectives, short sentences.** Opening a sentence with "So", "But", "Because", or "Although" is fine. One idea per paragraph.
- **Casual evaluation is in-voice. Drama is not.** "It is very useful for debugging" and "fluctuates a lot" are fine. "Cripples" and "game-changer" are not. Don't scrub prose to sterile.
- **State incompleteness plainly.** "TODO", "left for a later time", "needs tuning". Don't dress up unfinished work.
- **Examples come from real use, not invented scenarios.** Illustrate a property with operations the code actually performs or a project actually does ("configuration and reading streaming data chunks"), or state the property plainly. Don't make up a cast of application parts to dramatize it (~~"a GUI, a logging task and a control loop"~~).
- **Lead with what the reader gets.** Describe a page, tool, or feature by what it lets the reader do, not by what it replaces or argues against. Index entries, summaries, and opening sentences state the capability ("safe, idiomatic abstractions for FrontPanel-compatible FPGAs"). The case against an alternative goes in the body, once ("and why to use it instead of the C library" is an argument, not a description).

## Conventions

- **Match the comment density of the surrounding code.** Read the neighbors before writing one. In a file where each constant has a one-line doc, a new constant gets one line. Three lines where everything around it has one is a style break even when every sentence is true.
- **Doc comments on fields and constants are fragments.** Name the thing and its unit, then stop. Examples: `/// Integral of Vq (V*s)`, `/// Target DC bus voltage.`, `/// Nominal grid frequency, Hz.`, `/// ADC code for grid voltage on line 1 (Vgrid_L1)`. No "This field holds..." or "Used to compute...". Don't open with "This variant's" or "This field's". Drop the possessive prefix and start with the noun (`/// Position among all_labels`, not `/// This variant's position among all_labels`). If extra context is needed, make it a separate sentence rather than a trailing clause (`/// Entry index. The host uses it for time-axis placement.`, not `/// Entry index this line was emitted at, which is where a host places it on the time axis.`).
- **Lead with the concept in fragments.** The first noun phrase in a doc fragment should be the concept being documented, not a possessor or qualifier. `/// Runtime value for one entry field`, not `/// One field's runtime value from an entry`. If the concept appears after a possessive or a trailing "from/of/in" phrase, move it to the front.
- **Doc comments on types describe purpose, not contents.** A struct or enum doc says what the type *is for* and flags caveats or traps, not what fields it has. The reader already sees the fields. Don't narrate layout ("Holds the identifier, type, and tag") or assign container roles ("carries", "holds", "contains"). If a doc comment would be equally true for any struct with the same field names, it is describing layout, not purpose. State what the type means in the domain.
- **"Carry/carries/carried" is overused everywhere, not just on data types.** "Bullets carry explanations", "a log line carrying a frame", "the sentence carried nothing" all assign a container or transport role. Replace with a plain verb (has, includes, provides, added) or restructure.
- **Write derivations as arithmetic.** `/// Sampling period in seconds (= 1/HRTIM_FREQ)`, `// 64.5 sample + 8.5 SAR = 73 cyc/ch at 50 MHz = 1.46 µs/ch`. The formula is shorter and more exact than a sentence describing it.
- **Comment the item, not its callers.** A constant's doc says what the value is. Which functions read it, and when they recompute it, belongs at those functions.
- **No semicolon-joined narrative.** Two independent clauses spliced with a semicolon reads as generated prose. Use one sentence, or two.
- **Concrete references.** Use file paths, function names, register names, line numbers, pin names. `hrtim::configure_pins`, `app/src/config_manager.c`, `HRTIM1_MASTER`, 40 kHz, 5000 ticks. Show actual log output or code snippets when describing behavior.
- **Cite documentation by name.** Reference RM sections, datasheet tables, or schematic pages: "JEXTSEL=16 selects hrtim1_adctrig2 for ADC3 injected (RM0399 Table 215)."
- **Parenthetical asides for context.** Drop in clarifications inline rather than breaking flow: "ADC clock is 50 MHz (PLL2_P at 100 MHz with SYNC_DIV2, using `rcc_hclk4` from D3 domain)."
- **Pin and signal labels are noun phrases.** Just name what it is: `// Diff pair positive input`, `// Complementary outputs for upper half-bridge`. No verbs needed.
- **Bullets have explanations.** Each bullet is a noun + dash + one-line explanation, not a bare label.
- **Bold for load-bearing rules.** When a sentence is the take-away of a section, bold it. Use sparingly.
- **Mermaid diagrams for runtime relationships.** Sequence diagrams for flow over time, state diagrams for transitions. Skip the diagram if prose is already clear.

## Self-check before delivering prose

This style guide is a voice, not a word blacklist. Avoiding the banned words is not enough. After drafting any prose (docs, plans, PR descriptions, chat summaries), do a revision pass hunting these patterns specifically:

1. **Colons joining statements** ("The guiding principle: ...", "Decided: ...", "Every message is an envelope: a type tag, ..."). No exemption for "explanatory" colons. A colon is allowed only after a bold list label or before a code block or list. Everything else becomes a plain sentence.
2. **Semicolon-joined independent clauses.** Split into two sentences.
3. **Rhetorical-contrast or failure framing** ("measurable instead of invisible"). State the mechanism causally.
4. **Anthropomorphizing or colloquial verbs on software** ("keeps the GUI honest", "carries the workload"). Use neutral mechanical verbs.
5. **Vague or borrowed-register words in place of facts** ("cheap", "big step", "reach", "polish", "ships", "surfaced", "natural extension"). Name the concrete property or the actual work. This includes engineering vernacular that gestures at a property instead of stating it. "Hardwired" (say what is fixed and where), "thin wrapper/consumer" (say what it does and what it delegates), "golden fixtures" (checked-in captures with known expected results), "X owns Y" as a responsibility metaphor (say what X does or where the logic is). Reserve "owns" for literal Rust ownership, and even then "holds" is clearer.
6. **Rhetorical clefts asserting significance** ("This is the contract everything else implements", "The envelope is what makes the system modular"). State the concrete fact instead: "Every other crate implements these traits, so review them first."
7. **Coined metaphors as definitions** ("the Session is the pump", "the framer is the gatekeeper"). This is the root habit behind patterns 5 and 6, assigning a component a memorable identity instead of describing its behavior. If the next sentence states the mechanism, the metaphor sentence added nothing. Define real domain terms ("DC bus", "symbol"). Never coin your own.
8. **Accreted justification.** In-place edits add words and never remove them, so an iterated doc ends up defending every statement and repeating facts across sections. After a few editing rounds, reread the whole document and cut. State each decision once, keep rationale only where the decision isn't obvious, and delete anything a second section already says.
9. **Task framing leaking into prose.** Does a summary or label echo the instruction you were given ("discourage X", "steer away from", "why not", "instead of") rather than describe the content on its own terms? Rewrite it as what the reader can do with the thing.

**When rewriting docstrings, use the style-fix skill and iterate.** Don't hand-edit a few obvious cases and call it done. Run the scan script, do the manual-read passes pattern by pattern, and check rewrites against the catalogue before committing them. Repeat until a full pass finds nothing. Rewrites introduce new violations (especially role-assignment verbs and buried concepts), so the re-read pass is not optional.

**Default to "this has a violation" during manual-read passes.** The manual-read patterns (P1, P2, P3, P9, P11, P12) exist because they can't be caught mechanically. If you skim a sentence and think "probably fine," you are not doing the manual read. Check each sentence against the specific pattern you are scanning for. Reduced relative clauses ("a failure a host detected") are P12 hits even when the concept leads, because the verb at the tail forces a re-parse.

## Structure

- **READMEs / architecture docs:** 1-2 paragraph overview, then H2 per major component. Each component section covers what it does, why it matters, and key technical details.
- **User-facing doc pages follow Diataxis.** Before writing a doc or running a style check on it, ask me which Diataxis type (tutorial, how-to guide, reference, or explanation) applies to each file or kind of file. Don't pick the type yourself. In the question, include the action/cognition by study/work table and a one-line brief on each type (the text is in style-fix `SKILL.md` Phase 0). Keep each section within that type. Material of another type stays short and links to its own page. The style-fix skill runs the `diataxis` skill as its first phase.
- **Planning / process docs:** stream-of-consciousness is fine. Nested bullets with explanatory sub-bullets do most of the work. Don't over-organize.

## Avoid

- Emdashes. NEVER use emdashes. Don't use "--" in its place either, you should avoid that whole construct.
- **Dramatic verbs in technical context.** No "cripples," "kills," "nukes," "blows up," "hot path," "lands," "flips on." Use neutral mechanical verbs.
- **Anthropomorphizing hardware.** Peripherals don't "listen," "refuse," "silently ignore," or "complain."
- **Marketing speak.** No "leveraging," "robust," "powerful," "seamless," "cutting-edge."
- **Hedging.** No "possibly," "perhaps," "could be considered." If unsure, say so and why. Otherwise be direct.
- **Passive voice overload.** "The manager validates the configuration," not "The configuration is validated by the manager."
- **Academic formality.** "use" not "utilize," "start" not "commence," "then" not "subsequently."
- **Empty filler.** Cut "It is important to note that...", "As previously mentioned...", "In order to...".
- **Bare lists.** A list of single words with no explanation is rarely useful.
- **Unneeded framing breaking prose**. Use something like "This means that ..." instead of "The key insight: ..."
