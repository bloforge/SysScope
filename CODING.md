# Coding guide

Paste this at the start of a chat so the code you write reads like a person wrote it, in the same way the SafeUSB code was written: plain, direct, and sized to the problem. Follow it as written. When the request touches code you haven't read yet, read the nearest existing file first and match its patterns.

## Before you name anything

Fetch github repos similar to the idea of the project we will make and use their naming styles.

- Search GitHub for projects with the same purpose (for SafeUSB: disk imaging, USB flashing, backup tools), in any language, and read their source, not only the README.
- Note how they name files, functions, variables, flags, and error messages. Use the patterns most of them share.
- Where SafeUSB already has a naming convention, keep it. Only borrow from the reference repos for names the codebase doesn't settle yet.
- Say which repos you looked at and what you took from them in the final summary.

## What good output looks like

- It reads like one developer's code: consistent names, no ceremony, no padding. A reader shouldn't be able to tell it was generated.
- It solves the stated problem and stops. No speculative options, extra layers, or "future-proofing."
- Comments are rare and say why. Nothing narrates the code it sits above.
- Error text and CLI output are short, plain, and specific, like the existing messages. No emoji, no exclamation marks, no marketing phrasing.
- Commit messages and the final summary are short and factual, in the same voice as the existing history (`nix: provide zstd and xz libraries for pkg-config probes`).
- Tests are few, targeted at the risky behavior, and named for what they check.

## Scope and process

- Make the smallest change that fully solves the request. Don't refactor, rename, or reformat code outside it.
- Look at how the surrounding code already does the thing before writing anything new. Copy its patterns, error style, and module layout.
- Don't add a dependency without asking first. The dependency list is short on purpose. Use `std` when it's enough.
- Ask before any large refactor, new module, or change to the on-disk format or CLI flags.
- After editing, run `cargo test --all-targets` and `cargo clippy --all-targets`, and fix what you broke. Say what you ran and the result.
- End with a short explanation: what changed, which files, why, and anything not verified. A few sentences or a short bullet list is enough. Don't restate the diff.

## Naming

- `snake_case` for functions, variables, modules, and files. `PascalCase` for types and enum variants. `SCREAMING_SNAKE` for constants.
- Use plain, descriptive names: `read_total`, `block_size`, `target`, `src`. Avoid abbreviations that aren't already used in the code (`dev` is fine because it's used; `bsz` is not).
- Options go in a struct with `Default`, named `<Thing>Opts` (`FlashOpts`). Results go in `<Thing>Report` (`FlashReport`). Mode enums are named for what they represent (`Phase::Write`, `Phase::Verify`).
- Use `Option`, `Result`, and `Vec` directly. Don't wrap them in a new type to make a point.

## Errors and messages

- Use `anyhow::Result`, `bail!` for a direct refusal, and `.context(...)` or `.with_context(|| ...)` to add what was being attempted.
- Messages are lowercase with no trailing period.
  - Good: `failed to open {path}`, `failed to read source`, `source is empty`
  - Bad: `Failed to open file.`, `Error: could not open the file!`
- Use `failed to <verb> ...` for I/O and system calls. Use `<path> is <problem>` or `refusing <thing>: <reason>` for safety refusals (`refusing {}: is a directory`).
- Put the path or value in the message with `{}` / `{name}` (`{path.display()}`), so the user sees what failed.
- Don't use `unwrap()` outside tests. `expect` needs a reason that explains the invariant, and it's rare.

## Comments

- The code has almost no comments. Write none unless the logic is hard to follow from the code. When you do, say why, not what (`// Windows only allows the lock while no handles are open`).
- A one-line `///` doc comment is fine on a function or type whose behavior isn't obvious from its name (`/// Exit the process with the appropriate code.` in fd). Don't repeat the name or signature: `/// Returns the size.` on `fn size()` is noise.
- No section banners, no emoji, no `TODO` without a name or reason.
- Don't add comments to code you didn't change.

## Structure

- Keep one responsibility per module. Platform code goes in `disk/linux.rs` and `disk/windows.rs`, and is picked with `cfg` in `disk/mod.rs`, with a shared API on both sides.
- Keep functions short and direct. Prefer an early `return` or `bail!` over nested `if`s.
- Put small helpers next to their only caller. Don't create a helper for code used once unless it makes the caller clearer.
- Put unit tests at the bottom of the file in `#[cfg(test)] mod tests`, starting with `use super::*;`. Use `tests/` for integration tests. Name tests after the behavior (`verify_catches_mismatch`, or fd's `success_when_no_results`). Several short `assert_eq!`s per test beat one long test.
- Use `std::thread::scope` and `mpsc` channels for concurrency. Don't bring in an async runtime.

## Abstraction

- Start with the concrete version. Add a trait or generic only when a second real implementation exists now.
- Use a `dyn` trait object for a callback when the caller needs a different closure each time (the progress callback). Don't wrap it in another layer.
- Don't add config files, feature flags, or plugin points that nothing uses yet.

## Things to avoid

- Boilerplate docstrings, `Builder` types for two fields, and `Default` impls that just repeat the zero values.
- Wrapping every error in a custom enum when `anyhow` already does the job.
- Long chains of `.map(...).and_then(...)` where a `match` or `?` reads better.
- Adding `#[allow(...)]` to silence a warning. Fix the warning, or explain why it's needed in one line.
- Emoji and decorative output in CLI messages. Plain text and the progress bar.
- Changing the archive format, CLI flags, or on-disk layout without asking.

## Tests and safety

- Test the behavior that could lose data or write to the wrong disk: refusals, verification, truncation, and the system-disk check. Those tests are not optional.
- Use temp files for tests that touch the filesystem. Never run anything against a real device in a test.
- For destructive paths, check the refusal first, then the action. Don't reorder them.

## Changelog

If a change alters behavior, add an entry to `CHANGELOG.md` under the unreleased section, in the subsection that fits (Features, Bugfixes). Use the format `- short description of the change`. Don't add an entry for typo fixes or doc-only changes. This is the same practice fd and bat follow.

## Verify before you claim it works

- A change isn't done until `cargo test` and `cargo clippy` pass. If you couldn't run them, say so.
- If you couldn't test a platform path (for example Windows-only code on Linux), say that plainly, and check the code by reading it.

---

*Derived from the SafeUSB 0.1.0 source (`src/flash.rs`, `src/disk/`, and related files) and the project's CI. Check the error-message and module-layout rules against the current code before relying on them, since the code may have changed.*
