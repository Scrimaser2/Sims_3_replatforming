# Replatform

A modern life-simulation runtime in Rust: a data-oriented simulation core, an open-world
streaming district, deterministic autonomy/navigation, versioned save/load, and a Bevy-based
presentation layer. The product direction is described in [`PROJECT_PLAN.md`](PROJECT_PLAN.md).

## Workspace

| Crate | Responsibility |
| --- | --- |
| `crates/simulation` | Domain/runtime spine: fixed tick, scheduler, motives, actions, lifecycle, work, economy, population. |
| `crates/world` | World-owned object types, district topology, streaming residency. |
| `crates/autonomy` | Deterministic Utility/GOAP planner and decision diagnostics. |
| `crates/navigation` | Reservations, macro routes and movement leases. |
| `crates/persistence` | Versioned save envelope, migrations, validation, compaction and durable filesystem storage. |
| `crates/asset-adapter` | Bounded, runtime-independent glTF JSON metadata inspection. |
| `crates/presentation` | Bevy projection, fixed-tick adapter, placeholder 2D scene and HUD. |
| `crates/app` | Orchestration scenarios, characterization harnesses and binaries. |

## Build

Rust edition 2021, MSRV 1.94 (see `Cargo.toml`).

```sh
cargo build --workspace
```

## Run

Headless simulation (deterministic default scenario):

```sh
cargo run -p replatform-app --bin replatform-headless
```

Opt-in scenarios are selected with flags; `--help` lists them:

```sh
cargo run -p replatform-app --bin replatform-headless -- --help
```

GUI presentation (requires a GPU-capable host and a display):

```sh
cargo run -p replatform-app --bin replatform
```

Performance characterization:

```sh
cargo run -p replatform-app --bin replatform-performance -- --help
```

## Tests

```sh
cargo test --workspace
```

Focused suites can be selected per crate, for example:

```sh
cargo test -p replatform-simulation
cargo test -p replatform-persistence
cargo test -p replatform-app
```

## Local quality gates

There is deliberately no CI. The gates are run locally before a change is accepted:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
```

On macOS, `scripts/` contains the native alpha packaging and launcher helpers.

## License

Dual-licensed under either of:

- MIT license ([`LICENSE-MIT`](LICENSE-MIT))
- Apache License, Version 2.0 ([`LICENSE-APACHE`](LICENSE-APACHE))

at your option, matching `license = "MIT OR Apache-2.0"` in `Cargo.toml`.
