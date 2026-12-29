# Release packages and native artifacts

`src/workflow.ts` owns npm release policy and reuses package-artifacts/package-quality mechanics. `src/native/` owns desktop release orchestration. Cross-directory imports within this package use `#release/*`; sibling modules remain relative.

## Canonical release workflow

`.github/workflows/build.yml` runs on a new release tag, or through `workflow_dispatch` with an existing one. Release tags are stable `vX.Y.Z` or beta pre-releases `vX.Y.Z-beta.N` (`src/version.ts`). A dispatch uses the selected workflow revision but builds the immutable application commit resolved from that tag. The source must be an ancestor of the repository's default branch on GitHub.

1. **Plan:** refuse a release without its own update feed (see below), resolve the source commit, and generate the native matrix from `native/catalog.ts`.
2. **Frontend:** check that every place names the tag's version (`src/versions/`); build packages and icons once; prepare and pack npm archives without rebuilding. Archive the desktop icons and record the archive's SHA-256.
3. **Native:** six independent jobs (macOS arm64 and x64, Windows x64 and arm64, Linux x64 and arm64) check out that same source, verify and extract the shared inputs, and compile the native app (`rust/desktop`). `native/program.ts` refuses a program compiled with the wrong data id or update feed and puts it where Tauri's bundler looks; the program then opens a document, except on Windows ARM64, which is compiled on x64. `tauri bundle` packs and signs it with a generated config (`native/bundle.ts`), and collection packs the archives the bundler does not make. No native job uploads release assets.
4. **Publish:** require the complete matrix with identical source/workflow/run/attempt/frontend identity. Verify file inventories, hashes, every updater signature and the release version it records (the desktop updater sets `requireSignedVersion`), and exact source changelog notes. Generate the updater JSON (stable releases only), source/workflow manifest, and checksums; attest and verify the complete output set. Verify npm consumers and publish the original tarballs with npm provenance. Replace every expected draft asset, then download and verify all uploaded bytes.

Steps 2 and 3 are `.github/workflows/native-packages.yml`. `native-release.yml` runs them for a rehearsal on `native/linux-windows`, with an update key made for that run, and then verifies and assembles the set as step 4 does. It has no tag, no release secret and only read rights, so it cannot publish. A change of the root `package.json` starts it too, so a release commit is built and assembled under its own version, a beta included, before it is tagged.

Workflow tooling is checked out separately in `.pipeline` and installed from its own frozen lockfile where it runs. Application dependency installation and builds remain owned by the tagged checkout; rebuilding an older tag must not accidentally execute its older release orchestration. Dependency installation is not frontend/package compilation.

## The native app in Tauri's packages

The app is no Tauri app, but the packages are made by Tauri's bundler from `desktop/tauri.conf.json`, as those of 0.22.5 were. An installed 0.22.5 is only replaced by a package with the same MSI upgrade code, uninstall entry, package name and program name, and its updater reads only that bundler's signatures. What the native app does not have is taken out in `native/bundle.ts`: `pairdraw://` links, draw.io and Mermaid files, and the microphone entitlement.

This workflow builds only tags that contain `rust/desktop/packaging/linux/release.desktop`; rebuild an older tag with the workflow revision of its time.

The version is one number, in the root `package.json`. `bun run version:set X.Y.Z[-beta.N]` writes it in every place and `bun run check:version` finds those that differ. Fields that take only numbers get `X.Y.Z` where people read them and `X.Y.Z.N` where versions are compared: `CFBundleShortVersionString` and `CFBundleVersion` on macOS, the MSI's version on Windows, and Chrome's `version` beside its `version_name`.

## npm manifests

`tools/release/package-artifacts/src/publish/directories.ts` prepares each package's publish directory from its workspace manifest. Workspace manifests point their `bun` export and import conditions at TypeScript source, so the workspace runs packages from `src`; an installed copy cannot, because source modules import each other through `#` aliases that only the workspace tsconfig resolves. `publishPackageJSON` therefore drops every `bun` condition whose target starts with `./src/`, so Bun reads the built `dist` files as Node does, and replaces `workspace:` ranges with the release version. The consumer checks then install the packed tarballs under Node and Bun; `bun run test:packages` packs the same prepared directories, so it verifies the manifests that npm receives.

`@pairdraw/vue` compiles its components with the Vue plugin in production mode (`packages/vue/tsdown.config.ts`), so the published files carry no absolute source paths from the build machine.

## Update feed

The checked-in `desktop/tauri.conf.json` names no update feed: its updater `endpoints` and `pubkey` are empty and `createUpdaterArtifacts` is off, so local and fork builds never check for updates and never offer Pairdraw releases. Only a stable release adds a feed, compiled into the app and written to the bundler's config, from two repository variables read by `native/updater.ts`:

- `UPDATER_PUBLIC_KEY` (required): the base64 minisign public key, the same text `tauri signer generate` writes to its `.pub` file. It must pair with the `TAURI_SIGNING_PRIVATE_KEY` secret; the publish job verifies every updater signature against it. The upstream project's updater keys are refused.
- `UPDATER_ENDPOINT` (optional): where installed apps fetch `latest.json`; an `https` URL. It defaults to `https://github.com/<repository>/releases/latest/download/latest.json`, where this workflow publishes it. A feed serving the upstream project's releases is refused.

Changing either after a release strands installed apps on the old feed or key, so generate the key once and keep the private half safe.

## npm publishing

The publish job publishes the npm packages through npm trusted publishing, which each package must name this repository and `build.yml` for on npmjs.com. A repository without that setup sets the `NPM_PUBLISHING` repository variable to `manual`: the run then neither checks nor publishes npm versions, and a maintainer publishes the same tag's packages from a clean checkout (`cli.ts build`, `prepare`, `pack`, then `npm publish` of each tarball). Those packages carry no npm provenance, and `release-manifest.json` lists the CI tarballs, not the published ones.

## Pre-releases

A `vX.Y.Z-beta.N` tag runs the same workflow. npm packages publish under the `next` dist-tag, so `latest` stays on the last stable release, and the draft is marked pre-release and never latest. The desktop updater and download links follow GitHub's latest release, so neither picks up a beta. A beta also publishes no `latest.json`, so one marked as the latest release by mistake offers installed apps nothing. The app is "Pairdraw Native" with the identifier `engineer.badry.pairdraw.native`, the program `pairdraw-native` and data of its own, as developer builds are, so it can be installed beside a stable Pairdraw. It has no update feed: the next beta is downloaded by hand, and 1.0.0 does not replace it. The published files keep the `Pairdraw_` names. The changelog section is headed `## X.Y.Z-beta.N — YYYY-MM-DD` like any release.

## Draft publication

The workflow leaves the GitHub Release **draft**. After successful verification, publish it with the exact tagged changelog body and publish any accompanying security advisory separately. Never move a release tag to repair CI.

## Artifact policy and provenance

`native/catalog.ts` names the required assets. The bundler names them after `productName`; every published file is named `Pairdraw_*`. Collection takes exactly the bundles and signatures the catalog names, from the bundler's folder for each kind, and refuses missing, empty, or escaping files. Two archives are packed rather than copied (`native/pack.ts`): the signed macOS `.app` as `Pairdraw_<version>_<arch>.zip` with `ditto`, and on Linux the Debian package's files as `Pairdraw_<version>_<arch>.tar.gz`, which runs from any folder on a system with WebKitGTK. Packed archives are unsigned download-only files covered by the manifest, checksums, and attestations; the updater keeps using the macOS `.app.tar.gz`, the Windows installers, and the Linux packages.

GitHub's default provenance identifies the **workflow execution revision**, which can differ from the tagged application source in a manual rebuild. The independently attested `release-manifest.json` records both commits, the workflow run/attempt, shared frontend digest, target file digests, and npm tarball digests. Do not describe the default workflow provenance alone as proof of the application's checked-out source. npm also emits its own provenance from the same workflow execution; the signed manifest binds its exact tarballs to the application source.

Verify downloaded release files with:

```sh
gh attestation verify release-manifest.json --repo BadryansahBangsawan/pairdraw \
  --signer-workflow BadryansahBangsawan/pairdraw/.github/workflows/build.yml \
  --deny-self-hosted-runners
sha256sum --check SHA256SUMS
```

Each release asset, including `SHA256SUMS`, also has its own attestation. For a pinned audit, pass the independently obtained workflow commit to `--signer-digest`; compare the attested manifest's source commit with the immutable tag. Do not treat an unverified manifest as trusted configuration.

## Failure and recovery

- There are explicit job/build/startup/command deadlines. Native builds do not silently retry or upload partial release outputs.
- Missing or mixed matrix identities stop publication. Rerun **all jobs**, not only failed jobs, to obtain a single new run-attempt identity.
- Existing published GitHub releases, moved tags, unexpected draft assets, or already-published npm versions stop preflight. Already-published npm versions require an explicit provenance/recovery review; they are never silently mixed with this run. After that review, dispatch Build for the same tag with `npm_published_reviewed`: preflight then accepts the existing versions, publication skips them, and the run still attests, verifies, and uploads the draft assets.
- npm publication and GitHub multi-asset uploads are not atomic. A mid-publication failure requires review; the draft is not automatically published or deleted. A failed upload can leave a partial draft, not a successful canonical release.
- Caches improve repeat installs/builds but do not establish provenance. Their scope and writer limits are documented in `.github/actions/setup-bun/README.md`.
