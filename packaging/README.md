# Release preparation

Build from the repository root in Windows PowerShell. Install Rust stable MSVC, Visual Studio C++ tools for the target, Windows SDK, Node 24 and WebView2. The GitHub workflow tests pull requests and stages unsigned x64 and ARM64 builds on main or manual runs. It does not publish a release.

```powershell
npm ci
npm run package:extensions
.\packaging\build.ps1 -Arch x64
# On an ARM64 build host or with the MSVC ARM64 cross tools
.\packaging\build.ps1 -Arch arm64
node packaging/metadata.mjs
winget validate --manifest dist-release/0.3.1/winget/purevices.BetterDownloadManager.yaml
```

The staging directory is `dist-release/<version>`. The x64 output includes NSIS, MSI and portable builds. ARM64 uses NSIS and portable. Run `python tests/portable-smoke.py dist-release/0.3.1/x64/BetterDownloadManager-0.3.1-portable-x64.exe` on an interactive Windows test host. It briefly reveals the test window. The test uses a disposable profile under `src-tauri/target` and a loopback HTTP origin.

## Production signing

Public releases are signed for free through SignPath Foundation by `.github/workflows/release.yml`. See [signpath/README.md](signpath/README.md) for the one-time setup. The steps below are for signing with your own certificate instead.

In a trusted release environment, supply `BDM_SIGN_COMMAND` with a Windows signer command containing `%1` for the path, `TAURI_SIGNING_PRIVATE_KEY` for updater signing, its password if required, and the corresponding `BDM_UPDATER_PUBLIC_KEY`. Keep credentials outside the repository. Pass `-Signed` to the build script. The script checks Windows signatures on the EXE and installers. The metadata step takes the NSIS updater signatures and checks their version comments. Keep signed and unsigned output in separate staging directories.

Generate checksums after collecting each architecture and extension ZIP. Only signed artifacts produce `latest.json`. Test a real upgrade from the previous signed version before publishing the manifest. The WinGet manifest references the intended public release URLs. Local validation checks the schema and does not submit it.

## Store listing draft

**Better Download Manager** for Chrome, Microsoft Edge and Firefox

Send downloads to Better Download Manager for Windows. Choose which file types to capture, skip sites, review files on a page and follow transfers from the toolbar. Pause and resume files, refresh expired links or keep individual downloads in the browser. Requires the free Windows desktop app and its local connector.

For review, include the [privacy and permissions guide](../docs/extension-privacy.md), the setup and popup screenshots from `assets` and the ZIP for the correct browser. The desktop app must authorize the assigned Chromium store IDs before distribution. Firefox uses `better-download-manager@purevices.dev`. Test the store-signed builds with a clean profile before marking listings available.
