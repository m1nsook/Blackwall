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

## M1 — language expansion and managed heap (completed)

M0 is merged (PR #11). Final head 44b375d passed all three hosted conformance jobs: https://github.com/m1nsook/Blackwall/actions/runs/46160895164. M1 is a single integrated implementation milestone, not a production release.

Read the [language specification](docs/specification/language-m1.md), [heap contract](docs/implementation/managed-heap-m1.md), and [acceptance gates](docs/implementation/m1-acceptance.md). These contracts are initial engineering selections; validate and document any necessary corrections before departing from them.

- [x] Baseline M0 and inspect the frontend, verifier and runtime.
- [x] Implement canonical scalar aliases, contextual numeric literals, checked conversions and interpolation through verified bytecode.
- [x] Add category codes, bounded independent diagnostic reporting and CLI excerpts.
- [x] Intern structural types and implement optionals, arrays and nominal structs/enums.
- [x] Integrate the managed heap, precise bounded tracing and allocation accounting.
- [x] Add heap stress, reachability oracle, limit-boundary and aggregate conformance cases.
- [x] Verify the full M1 example and three-platform CI at the reviewed M1 head.
- [x] Record collector measurements and reviewed completion.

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
passed. [Draft PR #16](https://github.com/m1nsook/Blackwall/pull/16) received an
independent scalar review at `a9cca93`. The review is interim and applies
to the scalar checkpoint.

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

#### Local checks

Linux x86-64, Rust 1.100.1. A clean export of `05eaca3` passed both test
profiles, formatting and Clippy. The follow-up adds a regression case for
collection under cumulative arena metadata pressure.

| Command | Result with metadata-pressure regression |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed |
| `cargo test --locked` | 49 passed |
| `cargo test --locked --release` | 49 passed |
| `cargo run --locked --release --bin bwc -- run examples/hello.bw` | Exact output `Blackwall\n3\n` |
| `cargo run --locked --release --bin bwc -- run examples/m1.bw` | Exact output `Count: 4\n1\n4\n1.5\nfalse\n` |
| `node --test scripts/build-wiki.test.cjs` | 2 passed on `05eaca3` |
| `node scripts/build-wiki.cjs <new-output-dir>` | 20 wiki files generated on `05eaca3` |

The exploratory probe is ignored in the normal profiles and was run separately
on release commit `05eaca3`. Build it with
`cargo test --locked --release --lib --no-run --message-format=json` and run
the reported test binary with
`--exact vm::heap::tests::collector_probe --ignored --nocapture`.
On a Linux 6.18.57 x86-64 VM with three vCPUs on an Intel Xeon Platinum
8573C, one run allocated 204,800 objects and ran 200 sweeps over workloads
mixing reachable cycles and discarded objects. Total time was 12.63 ms
(about 16.2 million arena allocations/s including collection). Mean
collection pause was 19.05 µs and maximum pause was 105.15 µs. Peak accounted
live bytes were 163,984 and retained arena slot storage was 147,456 bytes.
The child process peak RSS reported by Python's `resource.getrusage` was
8,448 KiB. This is one synthetic arena measurement, with allocator and test
harness effects included in process RSS.

#### Hosted checks and review

Implementation commit `05eaca3` passed Linux, macOS and Windows in
[Rust run 46165385563](https://github.com/m1nsook/Blackwall/actions/runs/46165385563)
and [wiki validation](https://github.com/m1nsook/Blackwall/actions/runs/46165385506).
Final reviewed head 506d685d3165364f40b0e971ed1ff5ed537fa4e2 passed all three Rust jobs in [run 46165532589](https://github.com/m1nsook/Blackwall/actions/runs/46165532589) and [wiki validation](https://github.com/m1nsook/Blackwall/actions/runs/46165532596). Independent review verified the hosted checks and Linux logs (49 passed per profile; one ignored exploratory probe), inspected the integrated compiler, verifier, VM and tracing heap, and confirmed the previous interpolation accounting finding was addressed. No independent local rebuild was performed. The [reviewed PR #16](https://github.com/m1nsook/Blackwall/pull/16) was merged at 126b2183d14c25f86569d66edab177a03d746cb3. M1 is complete for the experimental slice; synthetic GC results are not application frame-time guarantees, and compiler resource usage, output/comparison cost and broader fuzzing still require evaluation before untrusted deployment.

## Active milestone M2 — modules and local packages

Read the [module specification](docs/specification/modules-m2.md), [package and lockfile contract](docs/implementation/packages-m2.md), and [acceptance gates](docs/implementation/m2-acceptance.md). The contracts specify initial delegated engineering decisions subject to implementation evidence.

- [ ] Baseline M1 and establish source graph/provider, source IDs and cross-file diagnostic provenance.
- [ ] Implement module syntax, visibility, qualified resolution and canonical type identity.
- [ ] Resolve bounded offline dependency graphs and enforce portable path policy.
- [ ] Implement deterministic lockfiles and project CLI, library verification, bundled standard-library seed.
- [ ] Extend compiler, verifier and VM conformance across source units while retaining M1 behavior.
- [ ] Verify relocation, stale-lock rejection, failure atomicity, path limits and adversarial graph cases.
- [ ] Run debug/release, exact examples, formatting, Clippy, three-platform CI and Wiki validation at the reviewed head.
- [ ] Document dependency review, verified results, remaining limitations and independent review.

No M2 production implementation or test results exist yet. Use the configured Codex environment for implementation.

### Next milestones

M3 validates native embedding through an independent host. M4 covers tooling, distribution and stabilization. SDK work belongs in a separate repository.
