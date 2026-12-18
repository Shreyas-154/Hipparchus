<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Microsoft Store package

Hipparchus goes to the Microsoft Store as an MSIX package. The Store signs it,
hosts it and updates it, so Store users see no SmartScreen warning and need no
certificate from us.

- `AppxManifest.xml`: the package's manifest. The identity, publisher and
  version are filled in by `build.ps1`.
- `listing.md`: the Store page's text, field by field.
- `build.ps1`: builds `Hipparchus-<version>-x64.msix` from the folder the
  portable zip is made from (`hipparchus.exe`, `skydata\`, `LICENSE`,
  `README.md`, `CREDITS.md`, `PRIVACY.md`), with the logos and tiles in
  `assets/brand/msix/` (drawn by `tools/pipeline/icon.py`).
- The release workflow runs it when the Store identity is set as repository
  variables, and keeps the package as a download of that run.

## What the package holds

The same program and data as the zip and the installer. It asks for two
capabilities: `runFullTrust` (an ordinary desktop program) and `location`
(Find my location; Windows asks the user first). It has no internet
capability: a copy installed from the Store knows it (it runs inside a
package), leaves out the update check, and makes no connection of its own.
About says the Store keeps it up to date. Settings written to `%APPDATA%`
are kept in the package's own folder by Windows and removed with it.

## Publishing, once

1. Sign in to Partner Center as an individual developer (free) and reserve
   the name "Hipparchus".
2. Under the app's **Product identity**, copy `Package/Identity/Name`,
   `Package/Identity/Publisher` and `Package/Properties/PublisherDisplayName`
   into the repository's Actions variables `STORE_IDENTITY_NAME`,
   `STORE_PUBLISHER` and `STORE_PUBLISHER_DISPLAY_NAME`. Check that the
   publisher display name is the one to show on the Store page.
3. The app must stay free, with no purchases or adverts: the star data from
   ESA's Hipparcos catalogue are licensed for non-commercial use only (see
   CREDITS.md).
4. The listing (`listing.md`) needs a privacy policy at a public web address
   (`PRIVACY.md`; the app can use the location), screenshots
   (`docs/images/`), a description and the age rating questionnaire.

## Each release

The release workflow builds the package with the version from the tag. Upload
it from the run's downloads to a new submission in Partner Center. The Store
certifies it, which can take up to three business days.

## Building and checking it by hand

```
packaging\msix\build.ps1 -Test -SourceDir dist\Hipparchus
```

`-Test` uses a placeholder identity and allows a `-dev` version. The package
then needs signing with a certificate the computer trusts before Windows will
install it. Alternatively, with Developer Mode on, register the unpacked
folder: `Add-AppxPackage -Register dist\msix-layout\AppxManifest.xml`. Remove
it again from Settings, Apps. `-SdkBin` points at another copy of
`makeappx.exe` and `makepri.exe`, such as the bin\<version>\x64 folder of the
Microsoft.Windows.SDK.BuildTools NuGet package.
