<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Windows packaging

- `hipparchus.iss` builds the per-user installer with [Inno Setup 6](https://jrsoftware.org/isinfo.php).
  It needs no administrator rights and installs to `%LOCALAPPDATA%\Programs\Hipparchus`.
- The release workflow (`.github/workflows/release.yml`) builds the app, the base star data,
  the portable zip and the installer, and attaches them to a draft GitHub release.

## The icon

`assets/brand/hipparchus.ico`, drawn by `tools/pipeline/icon.py`, goes into
`hipparchus.exe` with its version details when the app is built
(`crates/sky-app/build.rs`, with the Windows SDK's `rc.exe`), and is the
installer's own icon. Without `rc.exe` the program builds without it and
warns; the release workflow sets `HIPPARCHUS_REQUIRE_ICON` so it fails instead.

## Building an installer by hand

```
cargo build --release
python tools\pipeline\skydata.py all
mkdir dist\Hipparchus
copy target\release\hipparchus.exe dist\Hipparchus\
xcopy /E /I skydata dist\Hipparchus\skydata
copy LICENSE dist\Hipparchus\ & copy README.md dist\Hipparchus\ & copy THIRD_PARTY.md dist\Hipparchus\
"C:\Program Files (x86)\Inno Setup 6\ISCC.exe" /DAppVersion=0.1.0 /DSourceDir=%CD%\dist\Hipparchus /DOutputDir=%CD%\dist packaging\windows\hipparchus.iss
```

## Code signing

Releases are to be signed through the [SignPath Foundation](https://signpath.org/), which signs
open-source projects for free. Steps, once:

1. Apply at signpath.org with the repository link.
2. When accepted, add the SignPath GitHub Action to the release workflow, after the installer
   step, using the organisation and project IDs SignPath provides. The API token goes into the
   repository's Actions secrets, never into the repository.
3. Sign both `hipparchus.exe` (before the installer and zip are built) and the installer.

The signature names the SignPath Foundation as publisher.

## Still to do before the first release

- An `.ico` from a simplified small version of the mark, for the installer and the exe.
- Build the app as a Windows GUI program so no console window opens when it is started from the
  Start menu, while keeping `--help` and screenshot messages working from a terminal.
