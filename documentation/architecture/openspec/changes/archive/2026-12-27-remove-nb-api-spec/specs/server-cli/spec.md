## ADDED Requirements

### Requirement: Published nb-api dependency
The system SHALL depend on `nb-api` via a compatible crates.io published
version only, without a path dependency, so builds resolve the published
crate exactly as released. The manifest declares a compatible version
floor; `Cargo.lock` pins the exact resolution.

#### Scenario: Dependency declaration
- **WHEN** a consumer reads `nb-mcp-server/Cargo.toml`
- **THEN** the `nb-api` dependency specifies a compatible published
  version without a `path` field

#### Scenario: Build resolves published crate
- **WHEN** `cargo build` is run in `nb-mcp-server`
- **THEN** it resolves `nb-api` from crates.io and compiles successfully

#### Scenario: Tests pass with published crate
- **WHEN** `cargo test` is run in `nb-mcp-server`
- **THEN** it resolves `nb-api` from crates.io — including the
  dev-dependency with its `testing` feature — and all tests pass
