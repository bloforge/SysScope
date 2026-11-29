# Contributing

Thanks for looking at SysScope. This file says how to build it, how to test it, and what a change needs.

## Set up

1. Install Rust with [rustup](https://rustup.rs). Use the stable toolchain. The crate uses edition 2024, which needs Rust 1.85 or newer.
2. On Windows, either toolchain works:
   - **MSVC**, the default from rustup. It needs the Visual Studio C++ build tools.
   - **GNU**, with `rustup toolchain install stable-x86_64-pc-windows-gnu`. It needs a MinGW-w64 toolchain.
3. Clone the repository and build it:

   ```
   cargo build
   ```

SysScope needs Windows to do anything useful. You can still build and test the parts that do not need it. See the checks below.

## Run the checks

On Windows:

```
scripts\check.ps1
```

This runs formatting, clippy, and the tests. It runs them twice, once with the window and once with `--no-default-features`. It stops at the first failure.

On Linux or macOS:

```
bash scripts/check.sh
```

This runs the checks that do not need the window.

Run `cargo test --all-targets` and `cargo clippy --all-targets` while you work. CI runs the same checks, in its Windows and Linux jobs, from `.github/workflows/ci.yml`.

## House style

The style is in [CODING.md](CODING.md). Read it before you change code. The main points:

- Plain names, `snake_case` for functions and `PascalCase` for types.
- Errors use `anyhow`, with messages that are lowercase and have no period.
- Comments are rare. Write one only when the code alone does not say why.
- Keep changes small. Do not reformat code you did not change.
- Do not add a dependency without asking first. The list is short on purpose.

## Every value is a field

Every new value in the model must be a `Field`. A value is one of three things:

- **Available**, with the value.
- **Unavailable**, with a reason. The machine does not give it, or the program is not allowed to read it.
- **Failed**, with an error. Reading went wrong.

Do not use a plain value for something that Windows might not provide. Do not show a missing value as a failure. The window and the reports depend on this difference.

## Read only

Collectors must only read the system. Do not add a write, a service change, or a registry write to a collector.

The `optimize` module is the only code that changes Windows: the registry, the priority and memory of running programs, and files in the temp folder. Every change there starts from a button press. The settings file and the reports are SysScope's own output, and they are the only other files it writes. A new change needs four things: a test that runs in a temp folder, a confirm step if it deletes anything, a line in `docs/FEATURES.md`, and a note in the window that says what it touches. Never change services, drivers, or anything outside the user's own account.

## Tests

- Put unit tests at the bottom of the file, in a `tests` module.
- Name each test for what it checks.
- Use temp files for anything that touches the file system.
- Never run a test against a real device or a real user folder.
- Test the refusals and the redaction. Those tests are not optional.

## Pull requests

- Keep the checks green. `scripts\check.ps1` must pass on Windows, and `scripts/check.sh` must pass elsewhere.
- If a change alters behavior, add a line to the `Unreleased` section of [CHANGELOG.md](CHANGELOG.md).
- Say in the pull request what you changed and what you did not test.
