# Releasing 1.0.0-beta.1 and 1.0.0

The owner says yes to each release. The lead commits, merges and tags; the owner changes settings and publishes.
The policy behind the steps is in `tools/release/release-packages/README.md`.

## What the repository holds

Read from the logs of the run that released 0.22.5, on 2026-12-09. **Owner:** compare the names under Settings →
Secrets and variables → Actions.

| Name                                                                                                                       | Kind     | Then    | Without it                                   |
| -------------------------------------------------------------------------------------------------------------------------- | -------- | ------- | -------------------------------------------- |
| `TAURI_SIGNING_PRIVATE_KEY`, `..._PASSWORD`                                                                                | secret   | set     | no package is signed                         |
| `UPDATER_PUBLIC_KEY`                                                                                                       | variable | set     | the release stops at once                    |
| `CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_ACCOUNT_ID`                                                                            | secret   | set     | the website is not deployed                  |
| `UPDATER_ENDPOINT`                                                                                                         | variable | not set | the feed is this repository's, as wanted     |
| `NPM_PUBLISHING`                                                                                                           | variable | not set | the release publishes to npm itself          |
| `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | secret   | not set | ad-hoc signature, no notarization, as 0.22.5 |

Do not change the signing key: an installed 0.22.5 accepts only that one. Do not add Apple secrets just before a
release: no rehearsal has them, so that path would run for the first time on the tag.

There is no Homebrew, winget or other channel. A release reaches GitHub, npm, `ghcr.io` (Cloud image, when the release
is published) and pairdraw.dev.

## 1.0.0-beta.1

**Held since 2026-12-31:** no tag before section A of part 9 of `native-remaining.md` is done and the owner says yes again.
Steps 1 to 3 were done on 2026-12-30; steps 2 (rehearsal) and 3 are done again for the new commit.

1. **Owner:** says yes, and disables the Site workflow (Actions → Site → Disable workflow). Every push to `main`
   deploys pairdraw.dev, and the merge would publish the native app's guides while downloads still give 0.22.5.
   _Seen:_ Site is shown as disabled.
2. **Lead:** on `native/linux-windows`, `bun run version:set 1.0.0-beta.1`, `bun run changelog:assemble`, move the
   section under `## 1.0.0-beta.1 — <date>` with a first line saying it is a pre-release,
   `bun run check:changelog --release`, commit `Release v1.0.0-beta.1`, push.
   _Seen:_ Release rehearsal passes; its `assemble` log lists `Pairdraw_1.0.0-beta.1_…` and no `latest.json`. The
   native workflows pass too.
3. **Lead:** merges into `main` by fast-forward. `main` has no branch protection,
   ruleset or required check. _Seen:_ `git log -1 origin/main` is the last commit of `native/linux-windows`, and Site did not run. That is
   the release commit, or a repair above it: a pushed release commit is not moved, and the tag asks no name of a commit.
   A pull request would add CI, which fails on 2026-12-29 whatever the release: five old commit messages
   (`check:commits`), the folder layout below `rust/parity` and `tools/checks/docs/tests` (`check:arch`), and a new
   advisory for `vite` (`check:audit`). From then on the nightly App E2E and Heavy tests run on the merged code, and
   no workflow tests Rust on `main`.
4. **Owner:** `git fetch origin main`, `git tag v1.0.0-beta.1 <that commit>`, `git push origin v1.0.0-beta.1`, from a clone
   on their own computer: the cloud session may push branches and no tags (403 from its proxy). Not through GitHub's page for a new
   release, which would make a release that Build then refuses to touch.
   _Seen:_ Build passes (`plan`, `frontend`, six `native`, `publish`); without a cache the slowest job took 110 of its
   350 minutes. App E2E also starts on the tag and holds nothing back.
5. **Owner:** opens the draft: title `v1.0.0-beta.1`, **pre-release ticked, latest not**, 32 files and no
   `latest.json`. Publishes it.
   _Seen:_ `gh api repos/BadryansahBangsawan/pairdraw/releases/latest --jq .tag_name` still prints `v0.22.5`;
   `npm view @pairdraw/core dist-tags` shows `latest: 0.22.5` and `next: 1.0.0-beta.1`.

The beta is "Pairdraw Native" with its own identifier, program, data folder, keychain entry and document types, and no
update feed. It does share two things when a person uses both: MCP's port 7600, and the entry named `pairdraw` in an
agent's settings, which the app whose switch was turned on last owns.

## 1.0.0

1. **Lead:** as steps 2 to 4 above with `1.0.0`. The changelog gets one section against 0.22.5 in place of the beta's,
   opened by a short highlights paragraph. The sentences on 0.22.5 updating itself and on what comes
   over are in `changes/native-app` and `changes/built-in-mcp` of the commit before `Release v1.0.0-beta.1`. The rehearsal now also prints `latest.json`.
2. **Owner:** before publishing, checks that the draft is signed with the key 0.22.5 trusts:

   ```sh
   key_id() { jq -r '.platforms["linux-x86_64"].signature' | base64 -d | sed -n 2p | base64 -d | head -c 10 | tail -c 8 | od -An -tx1; }
   curl -sL https://github.com/BadryansahBangsawan/pairdraw/releases/download/v0.22.5/latest.json | key_id
   gh release download v1.0.0 -R BadryansahBangsawan/pairdraw -p latest.json -O - | key_id
   ```

   _Seen:_ `56 ce 2c 5a a0 f7 8d 17` twice. The draft has 33 files, and pre-release is not ticked.

3. **Owner:** publishes with "Set as the latest release". **From now on every 0.22.5 updates itself.**
   _Seen:_ `releases/latest` is `v1.0.0`, and an installed 0.22.5 offers the update.
4. **Owner:** enables the Site workflow and runs it on `main`; publishing a release does not run it.
   _Seen:_ <https://pairdraw.dev> offers 1.0.0 for download.

## Going back

1. **Owner, first:** edits the release `v1.0.0` and ticks "Set as a pre-release". No further app is updated.
   _Seen:_ `releases/latest` is `v0.22.5` again. Do not delete the release or move the tag.
2. **Owner:** runs Site again; runs Cloud image with the tag `v0.22.5`, which puts `latest` back on it; and for each
   public package `npm dist-tag add @pairdraw/<name>@0.22.5 latest`.
3. **Lead:** releases 1.0.1 with the repair. This is the way back for people who already have 1.0.0: the updater only
   takes a higher version, so none of them returns to 0.22.5 by itself.

Someone who cannot wait installs 0.22.5 from its release over 1.0.0 (Linux: `dpkg -i`, or `rpm -U --oldpackage`). Say
this to them:

- 0.22.5 finds its data as it was at the update: the native app only reads it and keeps its own elsewhere.
- What was made in 1.0.0 is not there: drafts, recovery copies, settings, recent files. Save drafts as files first.
- The import runs once. What is made in 0.22.5 after going back does not come into a later 1.x; save it as files.
- Keys in the system's keychain are used by both.

Installing 0.22.5 over 1.0.0 has not been run on any system, nor has 0.22.5 opening a file that 1.0.0 saved.

## Only the release itself shows

The real signing key, npm publishing, the attestations, the draft and its upload, and the update through GitHub's own
addresses.
