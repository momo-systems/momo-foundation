# PROJECT_STATE — momo-foundation

**Version:** 0.1.0 (Phase 1 migrated)
**Scope:** Bottom layer of the `momo-systems` workspace: primitive value types,
binding type definitions and the scene AST that every other Rust crate builds on.
Three crates live in the `rust/` workspace; no other repo code depends on changes
here yet.
**Authoritative docs:** `README.md`, `momo.package.json`, `rust/Cargo.toml`,
`../momo-engine/docs/contracts/` (package schema, layer contract).

## What this is

The foundation repo holds the shared vocabulary of the engine: `momo-primitive`
(value/line/text primitives), `momo-bindings-types` (config, fs, logger and
plugin types shared by the runtime and plugins) and `momo-scene` (scene document
AST with YAML serialization and undo/redo history). The crates were migrated
unchanged from the read-only archive (`D:\01_Projects\momo-engine\utils\`).

## Verified

| Check | Evidence |
|---|---|
| `cargo test --workspace` | exit **0** — 17 passed, 0 failed, 5 ignored: `momo-primitive` 7 unit, `momo-scene` 5 unit, `momo-bindings-types` 0 unit, doc-tests 5 passed / 5 ignored |
| `cargo test --workspace --locked` | exit **0** — same counts; `rust/Cargo.lock` generated and committed (92 packages locked) |
| Build environment | `VsDevCmd.bat -arch=amd64` + `CARGO_TARGET_DIR=D:\cargo-target\momo-studios`, from `rust/`; only warnings are the expected `serde_yaml 0.9.34+deprecated` semver-metadata notices |
| Source fidelity | all 10 copied `src/` files MD5-identical to the archive; crate manifests differ only in the two prescribed descriptions (`momo-primitive`, `momo-bindings-types`); `momo-scene` unchanged; no Rust source logic changed |
| Manifest/README | `momo.package.json` `build.test` = `cargo test --workspace`, `build.lint` null, all other fields unchanged; `README.md` status Phase 1 with crate table and test instructions |
| Archive | `D:\01_Projects\momo-engine` `git status` clean — read-only, untouched |

Environment note (approved): no C++ toolchain existed on this machine, so
Visual Studio Build Tools 2022 (17.14.47, VC workload + Windows SDK) was
installed to the spec path `D:\Tools\VS-BuildTools` on Sadik's approval
(2026-12-16).

## Open

- Phase 1 continues: next repo is `momo-language`, then `momo-plugin-sdk`,
  `momo-core`.

## Next action

Phase 1 step 2: migrate `momo-language` from the archive, then re-run
`cargo test --workspace --locked` and `momo doctor` in `momo-engine`.
