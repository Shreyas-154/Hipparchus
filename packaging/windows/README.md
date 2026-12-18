<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Windows packaging

- `hipparchus.iss` builds the per-user installer with [Inno Setup 6](https://jrsoftware.org/isinfo.php).
  It needs no administrator rights and installs to `%LOCALAPPDATA%\Programs\Hipparchus`.
- The release workflow (`.github/workflows/release.yml`) builds the app, the base star data,
  the portable zip and the installer, and attaches them to a draft GitHub release, with
  `latest.toml` for the update check.

## Making a release

1. Set `version` in the root `Cargo.toml` (for example `0.1.0`, without `-dev`), move the
   changelog's Unreleased entries under that version, and commit.
2. Tag that commit `v0.1.0` and push the tag. The workflow stops if the tag and `Cargo.toml`
   disagree, if the icon cannot be built into the exe, or if any part of the data is missing.
3. Check the draft release it makes, then publish it. Only then does the update check see it.
4. Set the version to the next one with `-dev` (`0.2.0-dev`) and commit.

## The update check

When the user allows it, the app reads
`https://github.com/Shreyas-154/Hipparchus/releases/latest/download/latest.toml`
once a day (`crates/sky-net/src/updates.rs`). GitHub serves it from the newest
published release; drafts and pre-releases are never "latest", so nothing is
announced until a release is published by hand. The file holds the version and
the star packs ready:

```toml
version = "0.2.0"
packs = ["extended"]
```

The release workflow writes it with `packs = []`; add a pack's key there once its
download is part of the release. The check works only while the repository is public.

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
copy LICENSE dist\Hipparchus\ & copy README.md dist\Hipparchus\ & copy CREDITS.md dist\Hipparchus\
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

- The Microsoft Store comes first (see `packaging/msix/README.md`): reserve the name in Partner
  Center, set the Store identity variables, and publish a privacy policy page.
- Make the repository public, so the GitHub releases, the update check and SignPath signing
  can follow.
