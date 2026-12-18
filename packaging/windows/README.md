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
download is part of the release.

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
copy LICENSE dist\Hipparchus\ & copy README.md dist\Hipparchus\ & copy CREDITS.md dist\Hipparchus\ & copy PRIVACY.md dist\Hipparchus\
"C:\Program Files (x86)\Inno Setup 6\ISCC.exe" /DAppVersion=0.1.0 /DSourceDir=%CD%\dist\Hipparchus /DOutputDir=%CD%\dist packaging\windows\hipparchus.iss
```

## Not code-signed

The installer and the zip on the Releases page are not code-signed. The first time one is
run, Windows SmartScreen may say it does not recognise the app: choose **More info**, then
**Run anyway**. The Microsoft Store copy is signed by the Store, shows no warning and is kept
up to date by the Store; the copy from the Releases page can check for new versions itself, if
the user agrees in the setup.
