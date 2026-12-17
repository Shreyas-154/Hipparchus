; Copyright (C) 2026 Shreyas
; SPDX-License-Identifier: GPL-3.0-or-later
;
; Inno Setup script for the Hipparchus installer. Per-user: needs no
; administrator rights and installs to %LOCALAPPDATA%\Programs\Hipparchus.
;
; Build (the release workflow does this):
;   ISCC.exe /DAppVersion=0.1.0 /DSourceDir=<folder with hipparchus.exe> /DOutputDir=<out> hipparchus.iss

#ifndef AppVersion
  #define AppVersion "0.0.0-dev"
#endif
#ifndef SourceDir
  #define SourceDir "..\..\dist\Hipparchus"
#endif
#ifndef OutputDir
  #define OutputDir "..\..\dist"
#endif

[Setup]
; Never change AppId: Windows uses it to recognise upgrades and uninstalls.
AppId={{A2A54D00-14EA-4705-A0DE-B56DE13A9094}
AppName=Hipparchus
AppVersion={#AppVersion}
AppPublisher=Shreyas
AppPublisherURL=https://github.com/Shreyas-154/Hipparchus
AppSupportURL=https://github.com/Shreyas-154/Hipparchus/issues
AppUpdatesURL=https://github.com/Shreyas-154/Hipparchus/releases
DefaultDirName={autopf}\Hipparchus
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#OutputDir}
OutputBaseFilename=Hipparchus-{#AppVersion}-windows-x64-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
LicenseFile={#SourceDir}\LICENSE
UninstallDisplayIcon={app}\hipparchus.exe
UninstallDisplayName=Hipparchus
; The installer's own icon; the shortcuts take the program's, built into
; hipparchus.exe. Both from tools/pipeline/icon.py.
SetupIconFile=..\..\assets\brand\hipparchus.ico

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{autoprograms}\Hipparchus"; Filename: "{app}\hipparchus.exe"
Name: "{autodesktop}\Hipparchus"; Filename: "{app}\hipparchus.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\hipparchus.exe"; Description: "Start Hipparchus"; Flags: nowait postinstall skipifsilent
