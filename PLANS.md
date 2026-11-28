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

- [x] Baseline M0 and inspect the frontend, verifier and runtime.
- [x] Implement canonical scalar aliases, contextual numeric literals, checked conversions and interpolation through verified bytecode.
- [x] Add category codes, bounded independent diagnostic reporting and CLI excerpts.
- [x] Intern structural types and implement optionals, arrays and nominal structs/enums.
- [x] Integrate the managed heap, precise bounded tracing and allocation accounting.
- [x] Add heap stress, reachability oracle, limit-boundary and aggregate conformance cases.
- [ ] Verify the full M1 example and three-platform CI at the reviewed M1 head.
- [ ] Record collector measurements and reviewed completion.

### Scalar implementation evidence

Rust 1.100.1 on `x86_64-unknown-linux-gnu`. Clean baseline
`de04bbf` passed all 19 tests with `cargo test --locked`.

| Command | Observed result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed |
| `cargo test --locked` | 30 passed |
| `cargo test --locked --release` | 30 passed |
| `cargo run --locked --release --bin bwc -- run examples/hello.bw` | Exit 0; exact output `Blackwall\n3\n` |
| `cargo run --locked --release --bin bwc -- run examples/m1-scalars.bw` | Exit 0; exact output `Count: 4\n1.6\n` |
| `node --test scripts/build-wiki.test.cjs` | 2 passed |
| `node scripts/build-wiki.cjs <new-output-dir>` | Generated 20 wiki files |

The scalar tests exercise all integer widths, float precision and nonfinite
failures, exclusive signed and unsigned 64-bit conversion limits, malformed
bytecode operands, interpolation, and bounded generated inputs. Compiler
spellings of scalar aliases resolve to the same internal type. The existing
VM has no cyclic guest object representation.

A fresh export of scalar implementation commit `1f5f257` also passed
formatting, Clippy and both 30-test profiles. Hosted conformance for that
commit passed on Linux, macOS and Windows in [Rust run 46163284349](https://github.com/m1nsook/Blackwall/actions/runs/46163284349).
The [wiki validation job](https://github.com/m1nsook/Blackwall/actions/runs/46163284387)
passed. [Draft PR #16](https://github.com/m1nsook/Blackwall/pull/16) has
no independent review yet.

The scalar checkpoint predates the integrated results below.

### Integrated M1 verification

The aggregate implementation uses one canonical structural type table, separate
nominal identities, and a verified generational-handle heap with precise
mark/sweep. The independent scalar review's interpolation finding is addressed
by checked sizing and a single charged reservation. Boundary tests also cover
concatenation and array growth. Adversarial tests cover deep expressions and
types, typed joins, foreign and stale handles, interrupted collection and real
guest record/array cycles. The collector uses non-moving logical handles;
generations protect slot reuse after reclamation.

Local and hosted evidence for the integrated candidate will be recorded below.
M1 stays open until the required verification and independent review are
confirmed on the integrated change.

### Next milestones

M2 adds modules and local packages. M3 validates embedding through an independent native host. M4 covers tooling, distribution and stabilization. SDK work belongs in a separate repository.
