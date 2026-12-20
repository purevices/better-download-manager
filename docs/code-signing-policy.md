# Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

## What gets signed

Only files built from this repository's source code by the [Release workflow](../.github/workflows/release.yml) on GitHub-hosted runners are signed:

- `BetterDownloadManager-<version>-portable-x64.exe`, the application itself
- `BetterDownloadManager-<version>-setup-x64.exe`, the NSIS installer
- `BetterDownloadManager-<version>-x64.msi`, the MSI installer

The application is signed first, and both installers are then built around that signed application and signed too. Each release is published on the [Releases page](https://github.com/purevices/better-download-manager/releases) with a `SHA256SUMS.txt` file. Third-party programs that Better Download Manager can launch, such as yt-dlp and ffmpeg, are not shipped or signed by this project.

## Team roles

| Role | Members |
|---|---|
| Committers and reviewers | [purevices](https://github.com/purevices) |
| Approvers | [purevices](https://github.com/purevices) |

Every change from anyone outside these roles is reviewed before it is merged. Each signing request is approved by hand in SignPath before a release is signed. All members use multi-factor authentication on GitHub and SignPath.

## Privacy policy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.

Better Download Manager only connects to the addresses you choose to download from, to the BitTorrent network for torrents you add, and to the update check if you turn it on in **Settings** (it is off by default). The browser extension talks only to the desktop app on the same computer. See the [extension privacy and permissions guide](extension-privacy.md) for details.

## Reporting a problem

If a signed file from this project looks wrong or harmful, [open an issue](https://github.com/purevices/better-download-manager/issues) or contact [SignPath Foundation](https://signpath.org).
