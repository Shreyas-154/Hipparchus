# Copyright (C) 2026 Shreyas
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Builds the Microsoft Store package (.msix) from the same folder the
# portable zip is made from: hipparchus.exe, skydata\, LICENSE, README.md,
# CREDITS.md and PRIVACY.md. The Store signs the package itself when it is submitted.
#
#   packaging\msix\build.ps1 -IdentityName <Name> -Publisher <CN=...> -PublisherDisplayName <name>
#   packaging\msix\build.ps1 -Test        (placeholder identity, for checking the package)
#
# The identity, publisher and publisher display name are the ones Partner
# Center shows under Product identity once the app's name is reserved.
# Needs the Windows SDK (makeappx.exe and makepri.exe).

param(
    [string]$SourceDir = "dist\Hipparchus",
    [string]$OutDir = "dist",
    [string]$Version = "",
    [string]$IdentityName = "",
    [string]$Publisher = "",
    [string]$PublisherDisplayName = "",
    # A folder holding makeappx.exe and makepri.exe with their support
    # files, if not the installed Windows SDK's (for example the
    # Microsoft.Windows.SDK.BuildTools NuGet package's bin\<version>\x64).
    [string]$SdkBin = "",
    [switch]$Test
)

$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..\..")

# The version: Cargo.toml's unless given. The Store wants four numbers,
# the last 0, and takes no "-dev".
if (-not $Version) {
    $line = Select-String -Path (Join-Path $root "Cargo.toml") -Pattern '^version = "(.+)"' | Select-Object -First 1
    $Version = $line.Matches[0].Groups[1].Value
}
$numbers = $Version.Split("-")[0]
if ($numbers -notmatch '^\d+\.\d+\.\d+$') { throw "The version '$Version' is not major.minor.patch." }
if ($Version.Contains("-") -and -not $Test) {
    throw "The version '$Version' is a pre-release; the Store takes released versions only (or use -Test)."
}
$packageVersion = "$numbers.0"

if ($Test) {
    if (-not $IdentityName) { $IdentityName = "Hipparchus.Test" }
    if (-not $Publisher) { $Publisher = "CN=Hipparchus Test" }
    if (-not $PublisherDisplayName) { $PublisherDisplayName = "Hipparchus test build" }
}
foreach ($pair in @(@("IdentityName", $IdentityName), @("Publisher", $Publisher), @("PublisherDisplayName", $PublisherDisplayName))) {
    if (-not $pair[1]) { throw "-$($pair[0]) is needed (from Partner Center, Product identity), or use -Test." }
}

# The SDK's tools: from the developer environment, else the newest SDK.
function Find-SdkTool([string]$name) {
    $candidates = @()
    if ($SdkBin) { $candidates += Join-Path $SdkBin $name }
    if ($env:WindowsSdkBinPath -and $env:WindowsSDKVersion) {
        $candidates += Join-Path (Join-Path $env:WindowsSdkBinPath $env:WindowsSDKVersion.TrimEnd("\")) "x64\$name"
    }
    $kits = "${env:ProgramFiles(x86)}\Windows Kits\10\bin"
    if (Test-Path $kits) {
        $candidates += Get-ChildItem $kits -Directory | Sort-Object Name -Descending | ForEach-Object { Join-Path $_.FullName "x64\$name" }
    }
    foreach ($path in $candidates) { if (Test-Path $path) { return $path } }
    throw "$name not found: install the Windows SDK."
}
$makeappx = Find-SdkTool "makeappx.exe"
$makepri = Find-SdkTool "makepri.exe"

$source = Resolve-Path $SourceDir
if (-not (Test-Path (Join-Path $source "hipparchus.exe"))) { throw "$source holds no hipparchus.exe." }
if (-not (Test-Path (Join-Path $source "skydata\stars.bin"))) { throw "$source holds no skydata\stars.bin." }
New-Item -ItemType Directory -Force $OutDir | Out-Null
$out = Resolve-Path $OutDir
$layout = Join-Path $out "msix-layout"
$images = Join-Path $out "msix-images"
foreach ($dir in @($layout, $images)) {
    if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
    New-Item -ItemType Directory $dir | Out-Null
}

# The program and its data, as in the portable zip, and the logos.
Copy-Item -Recurse (Join-Path $source "*") $layout
New-Item -ItemType Directory (Join-Path $layout "Assets") | Out-Null
New-Item -ItemType Directory (Join-Path $images "Assets") | Out-Null
Copy-Item (Join-Path $root "assets\brand\msix\*.png") (Join-Path $layout "Assets")
Copy-Item (Join-Path $root "assets\brand\msix\*.png") (Join-Path $images "Assets")

$manifest = Get-Content -Raw (Join-Path $PSScriptRoot "AppxManifest.xml")
$manifest = $manifest.Replace('$IDENTITY_NAME$', [Security.SecurityElement]::Escape($IdentityName))
$manifest = $manifest.Replace('$PUBLISHER$', [Security.SecurityElement]::Escape($Publisher))
$manifest = $manifest.Replace('$PUBLISHER_DISPLAY_NAME$', [Security.SecurityElement]::Escape($PublisherDisplayName))
$manifest = $manifest.Replace('$VERSION$', $packageVersion)
if ($manifest -match '\$[A-Z_]+\$') { throw "The manifest still holds $($Matches[0])." }
$manifestPath = Join-Path $layout "AppxManifest.xml"
[IO.File]::WriteAllText($manifestPath, $manifest, (New-Object Text.UTF8Encoding $false))

# The index Windows picks each logo's size from: built from the logos
# alone, so the sky data are not indexed as resources.
$config = Join-Path $out "msix-priconfig.xml"
& $makepri createconfig /cf $config /dq en-GB /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw "makepri createconfig failed." }
# One index for every scale: the <packaging> section would split the
# larger logos into files meant for a bundle of resource packages, which
# a single package leaves unread.
$pri = [xml](Get-Content -Raw $config)
foreach ($node in @($pri.SelectNodes("//packaging"))) { [void]$node.ParentNode.RemoveChild($node) }
$pri.Save($config)
& $makepri new /pr $images /cf $config /mn $manifestPath /of (Join-Path $layout "resources.pri") /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw "makepri new failed." }

$package = Join-Path $out "Hipparchus-$numbers-x64.msix"
& $makeappx pack /d $layout /p $package /o
if ($LASTEXITCODE -ne 0) { throw "makeappx pack failed." }
Remove-Item -Recurse -Force $images
Remove-Item -Force $config
Write-Host "Store package: $package (version $packageVersion, $IdentityName)"
