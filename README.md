# Momo Foundation

Shared primitive value types, binding type crates and the scene AST every other Rust crate builds on.

- **Status:** Phase 1 migrated — crates moved in from the read-only archive and tested
- **Owner:** Momo Systems
- **Contract:** `momo.package.json`
- **License:** MIT — see LICENSE and NOTICE.md

## Crates

Rust workspace at `rust/`:

| Crate | Path | Purpose |
|---|---|---|
| `momo-primitive` | `rust/momo-primitive/` | Primitive types for Momo (value, line, text, raw value). |
| `momo-bindings-types` | `rust/momo-bindings-types/` | Types shared by the Momo runtime and Momo plugins (config, fs, logger, plugin). |
| `momo-scene` | `rust/momo-scene/` | Modular scene document AST, YAML serialization, and undo/redo history for the Momo editor. |

## Testing

```sh
cd rust
cargo test --workspace
```

`cargo test --workspace --locked` must also pass once `rust/Cargo.lock` is committed.
