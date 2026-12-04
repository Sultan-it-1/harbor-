# Signing the Windows installer with SignPath

The [tauri-build](../.github/workflows/tauri-build.yml) workflow signs `harbor-windows-setup.exe`
through [SignPath Foundation](https://signpath.org/) (free for open source projects) once the
settings below exist. Until then it publishes the installer unsigned, as before.

1. Turn on two-factor authentication on GitHub. SignPath Foundation requires it for everyone on the
   project, on GitHub and on SignPath.
2. Apply on [signpath.org](https://signpath.org/) (Apply). The project's
   [code signing policy](../CODE_SIGNING_POLICY.md) is linked from the README, as they require.
3. Once accepted, in the SignPath project:
   - use [`artifact-configuration.xml`](artifact-configuration.xml) as the artifact configuration;
   - connect the project to GitHub (the trusted build system), so it accepts builds from this
     repository's workflow;
   - create an API token for a CI user that may submit signing requests to the release signing
     policy.
4. In this repository's Settings → Secrets and variables → Actions:
   - secret `SIGNPATH_API_TOKEN`: that API token;
   - variable `SIGNPATH_ORGANIZATION_ID`: the SignPath organization ID;
   - variable `SIGNPATH_PROJECT_SLUG`, only if the project's slug isn't `harbor`;
   - variable `SIGNPATH_SIGNING_POLICY_SLUG`, only if the signing policy's slug isn't
     `release-signing`.
5. Run tauri-build. After the Windows build, the release job submits a signing request and waits
   up to an hour for it to be approved on SignPath, then publishes the signed installer.

A signed installer shows the publisher instead of "Unknown publisher". SmartScreen can still warn
about a new release until it has been downloaded enough times.
