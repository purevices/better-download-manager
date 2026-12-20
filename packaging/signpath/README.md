# Signing with SignPath Foundation

Release builds are signed for free by [SignPath Foundation](https://signpath.org) through the [Release workflow](../../.github/workflows/release.yml). The public policy is in [docs/code-signing-policy.md](../../docs/code-signing-policy.md).

## One-time setup

1. Turn on two-factor authentication for the GitHub account. SignPath requires it for everyone on the project.
2. Apply at <https://signpath.org/apply>. Use these details:
   - Project: Better Download Manager, <https://github.com/purevices/better-download-manager>
   - License: MIT
   - Build system: GitHub Actions on GitHub-hosted runners (`.github/workflows/release.yml`)
   - Code signing policy: <https://github.com/purevices/better-download-manager/blob/main/docs/code-signing-policy.md>
   - Files to sign: the application EXE, the NSIS installer and the MSI
3. After approval, in the SignPath web app:
   - Add the predefined **GitHub.com** trusted build system and link it to the project.
   - Create (or rename) the project with the slug `better-download-manager`.
   - Add two artifact configurations with the slugs `app` and `installers`, pasting in [app.xml](app.xml) and [installers.xml](installers.xml). SignPath may add its own metadata restrictions to these.
   - Use the signing policy slug `release-signing` (SignPath Foundation usually provides it), with yourself as approver.
   - Create a CI user with submitter permission and copy its API token.
4. In GitHub, open **Settings → Secrets and variables → Actions** and add:
   - Secret `SIGNPATH_API_TOKEN`: the CI user's API token
   - Variable `SIGNPATH_ORGANIZATION_ID`: your SignPath organization ID
   - Variables `SIGNPATH_PROJECT_SLUG` and `SIGNPATH_POLICY_SLUG`: only if your slugs differ from the defaults above

## Releasing

1. Bump the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`, commit and push.
2. Push a tag such as `v0.3.2`. The workflow builds from that tag.
3. Approve the two signing requests in SignPath when they appear (the app first, then the installers). The workflow waits up to an hour for each.
4. The workflow creates a draft release with the signed files, the extension ZIPs and `SHA256SUMS.txt`. Check it and publish.

To sign a release that already exists, run the workflow by hand from the **Actions** tab with that tag. It replaces the unsigned files on the release with signed ones.

New certificates have no SmartScreen reputation yet, so the warning can still show for a while until enough people have downloaded the signed files.
