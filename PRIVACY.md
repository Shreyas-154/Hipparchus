<!--
Copyright (C) 2026 Shreyas
SPDX-License-Identifier: GPL-3.0-or-later
-->

# Privacy

Hipparchus is a planetarium that runs on your computer. This page says what
it keeps about you, and what, if anything, it sends.

Last changed: 19 December 2026.

## In short

There is no account, no advertising, no analytics and no tracking. What you
enter stays on your computer. The app connects to nothing on the internet
unless you turn on the update check, which the Microsoft Store version does
not have.

## What it keeps, and where

- **Your settings**, in two plain text files you can read and edit: your
  name if you give one, the place you observe from (its name, coordinates,
  height and time zone), how dark your sky is, and how you like the sky and
  the app shown. They are kept in your settings folder, `%APPDATA%\Hipparchus`
  (a copy installed from the Microsoft Store keeps them in its own folder,
  which Windows manages). They are never sent anywhere.
- **The update check's notes**, if you turn it on: when it last asked and
  which versions it has already told you about, in `updates.toml` in the
  same folder.

Uninstalling the app, or deleting that folder, removes them.

## Your location

Hipparchus asks for your location only when you press **Find my location**,
or each time it starts if you turn on **Find my location at start**. It asks
Windows' location service, and Windows asks for your permission first.
Windows decides how to find the computer (GPS if it has one, otherwise
nearby Wi-Fi networks), and may ask Microsoft's location service to do so,
under Microsoft's privacy statement. Hipparchus itself sends nothing. The
place found is kept in your settings only.

Finding a place by name works without any connection: the list of towns
and cities comes with the app.

## The update check

The copy of Hipparchus downloaded from its GitHub page can tell you when a
new version is out. It is off unless you turn it on, in the first-run setup
or in Settings. When it is on, once a day when the app starts, it asks
github.com for a small file naming the newest version. The request carries
the version you have, and, as every request on the internet does, your
computer's internet address, which GitHub receives under its own privacy
statement. No cookies are used and nothing is stored by the request. The
app downloads and installs nothing itself.

A copy installed from the Microsoft Store has no update check: the Store
keeps it up to date.

## Links

Links in the app, such as those in About, open in your web browser.

## Children

The app collects nothing from anyone, children included.

## Changes and questions

Any change to this page is made here, with its date. Questions about
privacy are welcome by email, at
[hello@hipparchus.app](mailto:hello@hipparchus.app), or on the project's
page, <https://github.com/Shreyas-154/Hipparchus>.
