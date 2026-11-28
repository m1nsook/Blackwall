# Blackwall active development plan

Updated 28 November 2026

Maintain this handoff in the same PR as substantial changes. Record observed
results and any remaining validation before closing a milestone.

## M0 — first executable Blackwall program

The milestone implements a standalone, single-file Blackwall compiler and
interpreter. See the [implementation contract](docs/implementation/first-executable.md),
[language slice](docs/specification/initial-language.md),
[grammar](docs/specification/grammar-v0.md) and [architecture decisions](docs/decisions/README.md).

- [x] Bootstrap the dependency-free Cargo package, pinned Rust toolchain and conformance fixtures.
- [x] Implement source spans, UTF-8 validation, lexer, parser and structured diagnostics.
- [x] Resolve symbols, enforce concrete types and lexical scope, and check returns.
- [x] Lower typed HIR to stack bytecode, verify it and execute it with configurable limits.
- [x] Implement `bwc check`, `bwc run` and host-provided `print`.
- [x] Run debug and release conformance suites locally. Configure a Linux, macOS and Windows CI matrix.
- [x] Document setup, examples, exit codes, resource accounting and constraints.
- [x] Verify the hosted CI matrix on the implementation PR.

### Verified on Linux

The checks below passed from a clean checkout of the implementation commit.

Toolchain: Rust and Cargo 1.100.1, rustfmt 1.11.0, Clippy 0.1.100, host
`x86_64-unknown-linux-gnu`.

| Command | Observed result |
| --- | --- |
| `rustc -Vv`, `cargo -V`, `rustup show`, `rustfmt --version`, `cargo clippy --version` | Confirmed compiler, Cargo, toolchain and check components |
| `cargo fmt --all -- --check` | Passed |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed |
| `cargo test --locked` | 19 passed |
| `cargo test --locked --release` | 19 passed |
| `cargo run --locked --bin bwc -- check examples/hello.bw` | Exit 0; empty program output |
| `cargo run --locked --release --bin bwc -- run examples/hello.bw` | Exit 0; exact output `Blackwall\n3\n` also asserted in both test profiles |

Evidence lives with the [CLI tests](tests/cli.rs),
[language and runtime tests](tests/conformance.rs) and
[verifier tests](src/bytecode/tests.rs). The [Rust workflow](.github/workflows/rust.yml)
passed on Linux, macOS and Windows for implementation commit `f045761`.
See [PR #11](https://github.com/m1nsook/Blackwall/pull/11) and its
[hosted conformance run](https://github.com/m1nsook/Blackwall/actions/runs/46160800815).

### Remaining limitations

M0 reports one compile error at a time. Verified bytecode is internal and compiled
in-process. Resource limits are deterministic accounting limits for documented
guest allocations and instruction dispatch. Blocking host output and process OOM
remain outside the VM's control. Backend benchmarking, tracing collection and
native host integration remain future work.

## Active milestone M1 — language expansion and managed heap

M0 is merged (PR #11). Final head 44b375d passed all three hosted conformance jobs: https://github.com/m1nsook/Blackwall/actions/runs/46160895164. M1 is a single integrated implementation milestone, not a production release.

Read the [language specification](docs/specification/language-m1.md), [heap contract](docs/implementation/managed-heap-m1.md), and [acceptance gates](docs/implementation/m1-acceptance.md). These contracts are initial engineering selections; validate and document any necessary corrections before departing from them.

- [ ] Baseline M0 and inspect current frontend/runtime.
- [ ] Extend canonical types, numeric literals, conversions, grammar and HIR.
- [ ] Implement optionals, arrays, nominal structs/enums and interpolation.
- [ ] Extend bytecode verifier and integrate bounded managed heap with precise tracing.
- [ ] Add diagnostics, stress GC and deterministic adversarial/conformance tests.
- [ ] Verify debug/release, exact example output, formatting, Clippy and three-platform CI.
- [ ] Record exploratory collector measurements, documented limitations and reviewed completion.

No M1 Rust implementation, tests or benchmarks exist yet. The design is ready for implementation after this batch is merged. Use Codex's configured Rust environment to execute and verify it.

### Next milestones

M2 adds modules and local packages. M3 validates embedding through an independent native host. M4 covers tooling, distribution and stabilization. SDK work belongs in a separate repository.
