# MECOMP Agent Guidelines

MECOMP is a Rust workspace for a local, metadata-enhanced music player. Prefer
small, surgical changes and preserve the existing separation between the
daemon, storage, analysis, protocol, and client crates.

## Repository map

- `core/`: Shared data structures, configuration, state, and utilities.
- `storage/`: SurrealDB-backed library persistence, schema definitions, and
  database operations.
- `daemon/`: Long-running gRPC server and the backend authority for playback,
  library, and state.
- `analysis/`: Audio decoding, feature extraction, embeddings, clustering, and
  recommendations.
- `cli/`: Command-line client for daemon RPCs.
- `tui/`: Terminal UI client.
- `mpris/`: MPRIS integration.
- `prost/` and `prost/proto/`: gRPC/protobuf definitions and generated types.
- `surrealqlx/`: SQLX-like SurrealDB helpers and macros.
- `one-or-many/`: Shared one-or-many collection abstraction.

The README contains the user-facing architecture overview. Each major crate also
has its own README describing crate-specific responsibilities and feature
flags. Treat those files and workspace manifests as authoritative because
feature flags and crate roles change over time.

## Architecture boundaries

- The daemon owns backend state and exposes it to clients through gRPC.
- Clients (`cli`, `tui`, and `mpris`) communicate with the daemon rather than
  treating the UI or client crate as the source of truth.
- Shared data structures belong in `core` or `prost`; storage-specific types
  belong in `storage`.
- Audio decoding and feature analysis belong in `analysis`. Keep the decoder
  output contract compatible: mono `f32` samples at 22050 Hz unless an
  intentionally lower-level API says otherwise.
- Database schema and query changes belong with `storage`; do not duplicate
  SurrealDB models across crates.
- Protocol changes start in `prost/proto/` and must be reflected in all affected
  server/client call sites.

## Build and test

This is a Rust 2024 edition Cargo workspace.

Common commands:

```sh
cargo fmt --check --all
cargo check
cargo check --all-features
cargo nextest run
cargo nextest run --profile ci --features mock_playback
cargo lint
cargo coverage
```

For a focused test run, prefer:

```sh
cargo nextest run -p <crate>
```

CI also verifies formatting, unused dependencies, tests with
`mock_playback`, normal and all-feature checks, and Clippy. Linux builds may
require ALSA, FFmpeg, pkg-config, and protobuf development packages; see the
README and CI workflow for the current package list.

Benchmarks use Criterion under each crate's `benches/` directory. Use the
existing benchmark structure and avoid changing benchmark inputs merely to
work around a production API change.

## Conventions

### Commits

Follow the repository's Conventional Commit style:

```text
<type>(<scope>): <imperative summary>
```

Use established scopes when they describe the affected area, such as `analysis`,
`daemon`, `storage`, `tui`, `cli`, `core`, `player`, or `prost`. Common types in
this repository include `feat`, `fix`, `refactor`, `perf`, `test`, `docs`, and
`chore`.

Examples:

```text
fix(tui): handle mouse events outside the dropdown border
refactor(simd): remove legacy cross-correlation code
chore(deps): remove obsolete dependency advisory
```

### Rust

- Preserve existing naming, module layout, error types, and public API patterns.
- Run `cargo hakari generate` whenever you add, remove, update, or change dependencies.
- Use the workspace dependencies before adding a new dependency.
- Check feature-gated code with `cargo check --all-features`, especially for
  daemon and TUI changes.
- Do not hand-edit generated output; update the source schema/build definition
  and run the project generation/build process.
- Run formatting and the smallest relevant test before broad validation.

#### Panic and global-state safety

- Avoid panic-prone code outside of tests and benchmarks: do not use
  `.unwrap()`, `.expect()`,
  unchecked indexing, integer casts that can truncate, or `todo!()` where an
  error can be returned or handled.
- Propagate fallible operations with `?` and return or construct the project's
  existing error types. For tests and setup code, use assertions or
  `unwrap`/`expect` only when failure should unambiguously stop the test.
- Prefer immutable configuration and dependency injection over shared mutable
  state. Avoid `static mut`, mutable globals, and global caches that introduce
  hidden cross-test or cross-request behavior.
- Immutable `static` constants and synchronization primitives such as
  `OnceLock` are appropriate when initialization is intentionally process-wide.
  Prefer scoped state or thread-local setup for test fixtures and runtime
  configuration.

#### Testing

- Add focused tests for behavior changes, especially boundary cases, error
  paths, feature-gated behavior, and platform-dependent code.
- Existing tests use `rstest`, `pretty_assertions`, and fixtures under
  crate-local `data/` directories.
- When one function has several meaningful inputs or edge cases, use `rstest`
  `#[case]` entries instead of duplicating test functions or loops that hide
  individual failures. Name cases with `#[case::descriptive_name(...)]` where
  names improve diagnostics.

  ```rust
  #[rstest]
  #[case::zero(Duration::from_secs(0), "0:00.0")]
  #[case::sub_second(Duration::from_millis(100), "0:00.1")]
  fn test_format_duration(#[case] input: Duration, #[case] expected: &str) {
      pretty_assertions::assert_eq!(input.to_string(), expected);
  }
  ```

- Use fixtures for shared setup, but keep each test independent and avoid
  mutable process-wide test state.
- Test the externally meaningful result, not implementation incidental details.
  Include negative/error cases for APIs that return `Result`.

#### Code coverage

The coverage workflow uploads workspace Tarpaulin XML to Codecov for
pull requests and `main`.

- Cover new branches and error paths, not merely the happy path.
- Run `cargo coverage` for a local Tarpaulin report when the change affects
  coverage-sensitive or otherwise difficult-to-test logic.
- Prefer focused tests that exercise the behavior; do not add brittle
  implementation-only tests solely to increase a percentage.
- High coverage alone is not sufficient; focus on meaningful tests
  that assert meaningful behavior, not just coverage metrics.

### Documentation

Update directly affected crate READMEs or public documentation when behavior,
feature flags, commands, or architecture actually change. Avoid duplicating
CI, manifest, or feature-flag details here if those files are maintained
sources of truth.
