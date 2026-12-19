<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Security

## Reporting a problem

Please report security problems privately, not in a public issue:
open the repository's **Security** tab and choose **Report a
vulnerability**, or email
[hello@hipparchus.app](mailto:hello@hipparchus.app). Only the maintainer
sees the report.

Include what you found, how to reproduce it, and what you think the
impact is. You will get a reply within seven days. Once a fix is
released, the report is published with credit to you, unless you prefer
not to be named.

## Supported versions

Only the latest release gets security fixes.

## What counts

Anything that could harm a user or their computer, for example:

- a data pack, settings file or theme file that crashes the app, makes
  it read or write outside its folders, or runs code;
- a way to install a data pack that does not match its checksum and
  signature;
- any network request the app makes without the user asking, or any
  request that sends more than it says;
- a problem in the installer, such as writing outside the user's folders.

## How Hipparchus is built to be safe

- No `unsafe` Rust unless unavoidable; each use explains why it is sound.
- Every file is untrusted input: sizes checked before reading, every read
  bounds-checked, impossible values refused, no panics on bad files. The
  parsers are fuzzed with cargo-fuzz.
- Data packs install only if their SHA-256 checksum and minisign
  signature match. Downloads use HTTPS only, with timeouts and size
  limits.
- No secrets in the repository and no API keys anywhere.
- CI runs clippy with warnings as errors, cargo audit and cargo deny on
  every change; Dependabot proposes dependency updates.
