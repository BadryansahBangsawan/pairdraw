# Bun workspace setup and release caching

This action installs the manifest-selected Bun version, restores its package download cache, and always runs `bun install`. It does not cache `node_modules` or skip frozen-lockfile installation on a cache hit.

- `cache-scope` separates independent workflow groups; the default is `workspace`.
- Keys include the runner OS and host architecture, not the cross-compilation target, plus `bun.lock`. Fallbacks preserve scope, OS and architecture.
- `cache-save: 'false'` makes a consumer restore-only. A writer saves immediately after successful installation, using the restore action's primary key, only on an exact-key miss. No dependency cache post-step runs after a long build.
- The desktop matrix designates one writer per host platform. The Windows ARM64 cross-build is a reader; package publication also reads the desktop Linux cache. Each macOS chip is built on its own kind of runner, so each writes its own cache; revisit writer selection if runner labels change.
- Bun executable caching is disabled explicitly. Dependency caching remains enabled, avoiding a separate executable cache upload lifecycle.

The release's Rust and Skia builds are cached apart from this, by sccache under `native-<system>-release-<label>-` (`.github/actions/native-*`), saved also after a failure.

## Limits

GitHub isolates caches by ref. One release tag cannot restore another tag's caches. Another attempt at a tag starts from that tag's caches, and any release from those the default branch saved.

Other callers retain the default writer behavior. Concurrent writers in the general `workspace` scope may still race; the single-writer policy here is specifically for the desktop release matrix, not a repository-wide cache scheduler.

## Upstream references

- [Rust cache workspace and key configuration](https://github.com/Swatinem/rust-cache#example-usage).
- [setup-bun inputs, including executable caching](https://github.com/oven-sh/setup-bun#inputs).
- [Restore-only cache action](https://github.com/actions/cache/blob/main/restore/README.md).
- [GitHub cache scope restrictions](https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching#restrictions-for-accessing-a-cache).
