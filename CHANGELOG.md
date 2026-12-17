# Changelog

All three packages (the `lefsim` crate, the Python wheel and the npm package)
share one version. While the version is 0.x, a minor release may break the API
in any language *or change seeded trajectories*; a patch release does neither.
Model JSON files carry their own format version.

## Unreleased

Internal refactors of the Rust core. Seeded trajectories are unchanged in all
three languages.

- Rust: entities live in index arenas instead of `SlotMap`s. A LEF's key is its
    `lef_id`, and its legs' keys are `2 · lef_id` and `2 · lef_id + 1`.
    `World::legs()` and `World::lefs()` return the new `Arena` type, which has
    `SlotMap`'s read methods. `slotmap` is no longer a dependency.
- Rust: `OccupancyBucket` is a fixed two-slot type instead of a `SmallVec`
    alias; `World::legs_at` is unchanged.
- Rust: a custom `Spawn` rule must return a site on the lattice that no leg
    occupies. This is now documented and checked after every sample: a rule that
    breaks it panics instead of corrupting the world.

## 0.1.0 - 2026-10-16

First release: the Rust core, Python bindings (Arrow output, Parquet event logs,
replay) and the WebAssembly/TypeScript package.
