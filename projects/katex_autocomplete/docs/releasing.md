# Releasing

For the owner. Nothing is published yet, and no agent publishes, creates an
account or reserves a name. The design is
[the M9 design](rust-release-design.md), sections 6 and 7.

A crates.io version can be yanked but never deleted or replaced, so a bad
release is fixed by the next patch version.

## What is published

In this order: `katex-complete-catalog`, `katex-complete`,
`katex-complete-memory`, `katex-complete-lsp`, `tauri-plugin-katex-complete`
(crates.io), then `katex-complete` and `tauri-plugin-katex-complete-api` (npm).
The CLI, the WASM crate and the evaluation harness are never published to
crates.io.

## Before anything

- `npm run release:check` passes. It needs the built WASM and guest packages:

  ```powershell
  npm ci
  npm run wasm:build
  npx tsc -b --force packages/katex-complete-wasm
  cd rust/crates/tauri-plugin-katex
  npm ci
  npm run build
  cd ../../..
  npm run release:check
  ```

- `node scripts/release-publish.mjs` prints the publish order and which step
  holds which token. Without `--execute` it touches no registry.

## Checklist

1. The names are chosen (design section 6, scheme A, npm unscoped) and the
   rename is done ([names](#names)). Look every one up again by hand. "Not
   found" (HTTP 404) means free, not reserved:
   - `https://crates.io/api/v1/crates/<name>`
   - `https://registry.npmjs.org/<name>`
2. Create the crates.io account (with a verified email) and the npm account. The
   names are unscoped, so no npm scope is needed.
3. Merge `rust-engine` into `main`. Wait for green CI. Run the `KaTeX Release`
   workflow once by hand (`workflow_dispatch`, a dry run that stops after the
   checks) and read the file lists of its artifacts. The button appears only
   when the workflow file is on the default branch.
4. Make the release commit:
   - `publish = true` in the `Cargo.toml` of each of the five published crates
     (replacing `publish.workspace = true`, and `publish = false` in the
     plugin). Never in `[workspace.package]`: that would make the CLI, WASM and
     eval crates publishable;
   - remove `"private": true` from `packages/katex-complete-wasm/package.json`
     and `rust/crates/tauri-plugin-katex/package.json`;
   - change the two rules of `scripts/check-workspace-lint.mjs` that require
     them to be private;
   - date `## [0.1.0]` in [the changelog](../CHANGELOG.md), and change its
     "Nothing has been published yet";
   - rewrite the "not published" sentences: the top `README.md`
     (status, and the Tauri and Rust quick starts, which can name the registry
     versions), `rust/README.md`, `editors/README.md`, the WASM package's README and the READMEs
     of the published crates that have one (`katex-complete-catalog`,
     `katex-complete`, `katex-complete-memory`, `katex-complete-lsp`,
     `tauri-plugin-katex-complete`, including its
     "After the first release" paragraph). Keep the sentence in the README of
     `katex-complete-cli`, which is never published;
   - remove the `-b rust-engine` note under "Quick starts" in the top
     `README.md`.
5. On GitHub, under the repository's settings:
   - create the environment `katex-release`: you are the required reviewer (turn
     administrator bypass off if offered); deployment is allowed from tags
     `katex-v*` only, with no branches;
   - add a tag ruleset so that only you can create `katex-v*` tags;
   - add `CARGO_REGISTRY_TOKEN` and `NPM_TOKEN` as secrets **of that
     environment**, never of the repository or the organisation. The crates.io
     token has the scopes `publish-new` and `publish-update`, is limited to the
     chosen names (patterns such as `katex-complete*` and
     `tauri-plugin-katex-complete`, if they cover crates that do not exist yet) and expires in a few days. The npm token is granular and
     short-lived.

   These settings are the guard: without them, a workflow changed on a branch
   could reach the tokens.

6. `git tag katex-v0.1.0` and `git push origin katex-v0.1.0`. Approve the run
   **twice**: once for `publish-core` and once for `publish-rest`. In between,
   `package-plugin` compiles the plugin with no token.
7. Check the crates.io pages and the docs.rs builds, `cargo install katex-complete-lsp`,
   an install from npm, and the README quick starts in their registry form.
8. Set up [Trusted Publishing](#trusted-publishing), then revoke both tokens.

## If a run fails

- A version already on a registry is skipped only if its checksum is the one of
  what would be uploaded. So use **Re-run failed jobs**, which keeps the checked
  artifacts. "Re-run all jobs" builds the npm tarballs again, and if their bytes
  differ the checksum check stops the run.
- A checksum mismatch means: check who owns the package before doing anything
  else.
- If the failure needs a change of the code, raise the version everywhere and
  tag again.

## Trusted Publishing

It can be set up only after the first release, one package at a time.

- crates.io, for each of the five crates: the crate's Settings, Trusted
  Publishing, add GitHub: owner `arewecoding`, repository
  `on-device-autocomplete-research`, workflow `katex-release.yml`, environment
  `katex-release`.
- npm, for each of the two packages: the package's settings, Trusted Publisher,
  GitHub Actions, with the same repository, workflow and environment.

Pin the environment in both, so that no other workflow or branch can publish
without your approval. (That crates.io lets the environment be pinned is not
verified.)

**The workflow needs a change before the second release.** It passes the two
secrets to `cargo publish` and `npm publish`; with the tokens revoked, the
crates.io steps have no token. Add the `rust-lang/crates-io-auth-action` step
(pinned by commit) to `publish-core` and `publish-rest` and pass its token as
`CARGO_REGISTRY_TOKEN`. For npm, remove `NODE_AUTH_TOKEN`; npm needs CLI 11.5.1
or later and Node 22.14 or later (that the `.npmrc` written by `setup-node` does
not get in the way is not verified).

## Versions

- The first release is `0.1.0`. All crates and both npm packages move together,
  with one changelog. The tag is `katex-vX.Y.Z`.
- Before 1.0 a breaking change raises the minor version, anything else the
  patch.
- Covered: the public Rust API, JSON field names and error codes, LSP setting
  keys, plugin command and permission names. Not covered: ranking and scores,
  diagnostic order beyond the first, CLI output, `Debug` output.
  `grammar::vocab` and the catalog types may change in any minor version before
  1.0.
- A fix that brings `check` closer to KaTeX is a patch; a new pinned KaTeX
  version raises the minor version and is named in the changelog. The plugin
  re-exports `katex_complete`, so a breaking core release is a breaking plugin
  release.
- The oldest Rust is 1.85 for the libraries and the server and 1.92 for the
  plugin; raising it raises the minor version.
- After 0.1.0, add `cargo-semver-checks` to CI.

## Names

Chosen 2026-12-30. The crate folders in `rust/crates/` and
`packages/katex-complete-wasm` keep their old names.

| Published name                    | Registry  | Folder               | In code, or the binary               |
| --------------------------------- | --------- | -------------------- | ------------------------------------ |
| `katex-complete-catalog`          | crates.io | `katex-catalog`      | `katex_complete_catalog`             |
| `katex-complete`                  | crates.io | `katex-complete`     | `katex_complete`                     |
| `katex-complete-memory`           | crates.io | the same             | `katex_complete_memory`              |
| `katex-complete-lsp`              | crates.io | `katex-lsp`          | binary `katex-lsp`                   |
| `tauri-plugin-katex-complete`     | crates.io | `tauri-plugin-katex` | permissions `katex-complete:*`       |
| `katex-complete`                  | npm       | the WASM package     | the same                             |
| `tauri-plugin-katex-complete-api` | npm       | the plugin           | `invoke("plugin:katex-complete\|…")` |

Inside the workspace the catalog is still the dependency `katex-catalog`
(`package = "katex-complete-catalog"`), so the code says `katex_catalog`.

`katex-complete` is both a crate and an npm package, so
`release-publish.mjs --only` picks the crate, and `--only ... --npm` the npm
package.
