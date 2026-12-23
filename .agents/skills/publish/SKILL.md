---
name: publish
description: Prepare and verify a stopdividingbyfour release PR, rebuild artifacts, or publish an approved version to PyPI, npm, and crates.io. Covers the first release, version tags, GitHub Releases, and retries.
---

- Run commands from the repository root. Check the requested version and which steps the user authorized. Keep credentials, login prompts, and two-factor codes on the maintainer’s machine.
- **Prepare the version PR**
  - Start from the latest `main` with full Git history. Use the tool versions in `mise.toml`. Install the locked workspace dependencies with `mise exec -- pnpm install --frozen-lockfile`.
  - For a higher version, preview `mise exec -- pnpm nx run @stopdividingbyfour/workspace:prepare-release <version> --output-style=static`. This calls only the version phase of Nx Release. Use a stable version without the `v` prefix. Append `--write` to apply an approved bump. Leave tagging and publishing to the steps below.
  - Check `Cargo.toml`, `Cargo.lock`, `bindings/node/package.json`, and `bindings/node/native.js`. Python inherits the Cargo version. For a rebuild of the current version, skip the bump.
  - Run `mise exec -- pnpm nx run @stopdividingbyfour/workspace:check` and commit the intended changes. Open the release PR against `main` before tagging anything.
- **Verify the artifacts**
  - Run `mise exec -- pnpm nx run @stopdividingbyfour/workspace:package-crates --output-style=static` from the clean commit. Expect one dry-run archive per entry in the [release catalog’s `crates` list](../../../tools/lib/catalog.mts). Review the source and generated model data in `target/package/tmp-crate/`.
  - Check the PR head and the Check workflow in `.github/workflows/check.yaml`. Verify five wheel installation tests and five npm installation tests covering both WASM and native bindings.
  - Download `npm-tarballs` and the five `wheel-*` artifacts from that run. Confirm the wheel versions and use `verifiedTarballs` in `tools/lib/packages.mts` to verify all six npm packages against the release catalog.
  - For a PR or build-only request, stop here. Report the commit, checks, and artifact locations. Do not merge, stage packages, dispatch Publish, push a tag, or create a GitHub Release.
- **Bootstrap new package names after approval and merge**
  - Confirm the approved commit on `main` matches the reviewed source. Before tagging `v<version>`, bootstrap any new npm or crates.io names. The tag preflight checks every name before any registry upload.
  - For the first PyPI release, confirm the pending publisher and run `gh workflow run publish.yaml --ref main -f pypi_only_version=<version>` only with approval to publish Python.
  - For npm, run `npm login` and `npm whoami` locally. After staging approval, run `mise exec -- node .github/scripts/bootstrap-npm.mts <tarball-directory> <version>`. This stages new names, including those with only the public `0.0.0-stage` placeholder. Review native packages before approving `stopdividingbyfour` when both are new. Before retrying, use `npm stage list` to review pending uploads and resolve them with the maintainer.
  - For Rust, repeat the dry run at the merged commit. After upload approval, use a short-lived local credential and run `mise exec -- pnpm nx run @stopdividingbyfour/workspace:publish-crates --output-style=static`. Revoke the bootstrap credential afterward.
  - With approval, configure each new crate and npm package to trust `yujonglee/stopdividingbyfour`, workflow `publish.yaml`, environment `release`. Enable direct npm publishing only when the next automated release is ready. Each new npm configuration needs a successful publish within two days.
- **Publish later versions**
  - After approval, verify the exact merged commit belongs to `origin/main`, its version matches the release, and the tag is unused. Run `git tag -a v<version> <merge-sha> -m "v<version>"` and `git push origin v<version>`.
  - Monitor `.github/workflows/publish.yaml`. It reruns Check, publishes to the three registries, and creates the GitHub Release last. The npm platform packages precede the main package. Cargo orders the crates by dependency.
  - On partial failure, check what reached each registry. Retry failed jobs on the same commit only when safe. Stop on a checksum mismatch or a yanked crate. Never move a published tag.
