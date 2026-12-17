<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Contributing to Hipparchus

Thank you for helping. Bug reports, accuracy checks against other
references, translations and code are all welcome.

## Before you start

- For anything larger than a small fix, open an issue first so the
  approach can be agreed.
- Read [DESIGN.md](DESIGN.md) before changing anything visible.
- Read [docs/architecture.md](docs/architecture.md) for where code goes.

## Setting up

See "Build from source" in the [README](README.md). Run the checks
before sending a change:

```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
cargo +nightly fuzz run text_files     # needs cargo-fuzz and a nightly toolchain
```

Some command-line examples, for trying a change:

```
hipparchus --place "San Pedro de Atacama" --look "Large Magellanic Cloud" --fov 60
hipparchus --look "Orion Nebula" --fov 5 --screenshot orion.png --size 1920x1080
hipparchus --look M31 --ui --open sky --screenshot settings.png
hipparchus --help
```

On Windows a release build is a windowed program, so no console window
opens behind it. Started from a terminal it prints there all the same,
but Command Prompt does not wait for a windowed program: its prompt
comes back first. `start /wait hipparchus --help` waits; PowerShell and
Git Bash wait when the output is piped (`hipparchus --help | more`). A
debug build keeps its own console.

To measure a change's cost, draw frames without a window, on each kind of
graphics the computer has:

```
hipparchus --gpu list
hipparchus --gpu integrated --bench 200 --size 1920x1080 --look M42 --fov 2
hipparchus --gpu software --bench 10 --quality low
```

## Rules

- **Accuracy**: astronomy code comes with tests against a published
  reference (JPL Horizons, ERFA, or a worked example from a textbook),
  with the tolerance stated.
- **Layering**: sky-core uses no other crate; drawing never depends on
  the interface; only sky-net touches the network.
- **No `unwrap` or `expect`** outside tests unless the reason it cannot
  fail is written next to it. No `unsafe` without a `SAFETY` comment.
- **Errors**: `thiserror` in library crates, `anyhow` only in the app.
- **New dependencies** need a reason in the commit message, a
  licence that `cargo deny` accepts, and as few transitive crates as
  possible.
- **Dependency updates**: Dependabot's weekly pull requests are notices,
  not merges, since their commits carry the bot's name. Make the update
  in a commit of your own and close the bot's pull request.
- **Data and artwork**: never copy code, constellation figures, textures
  or sky-culture data from Stellarium or any other project. Studying how
  others solved a problem is fine; copying is not. Every new dataset
  needs a licence compatible with GPL-3.0 and an entry in
  [THIRD_PARTY.md](THIRD_PARTY.md).
- **Copy**: short, plain and specific, as in DESIGN.md section 9.
- **Settings**: a new setting is one declaration in
  `crates/sky-ui/src/settings.rs` (key, label, help, kind, range). The
  panel, the files and `docs/settings.md` follow from it; regenerate the
  page with `HIPPARCHUS_BLESS=1 cargo test -p sky-ui reference_is_current`.
- **Comments** explain why, not what.
- **File header**: every source file starts with

  ```
  // Copyright (C) 2026 Shreyas
  // SPDX-License-Identifier: GPL-3.0-or-later
  ```

- **Commits** follow [Conventional Commits](https://www.conventionalcommits.org/)
  (`feat:`, `fix:`, `docs:`, `refactor:`, `test:`, `chore:`), and update
  [CHANGELOG.md](CHANGELOG.md) for anything a user would notice.

## Licence of contributions

By contributing you agree that your contribution is licensed under the
GNU General Public License, version 3 or later, like the rest of
Hipparchus.
