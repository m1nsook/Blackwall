# Blackwall active development plan

Updated: 28 November 2026

This is a living milestone handoff. Maintain it in the same PR as substantial changes. Keep exact commands, observed results, remaining work and links to evidence; do not mark a gate complete based only on design.

## Active milestone M0 — first executable Blackwall program

Target: operational language in 2027, no artificial calendar delay.

Prerequisites: accepted initial architecture, executable-slice grammar, compiler/runtime contracts and reproducible validation plan. This foundation batch defines those contracts; no implementation is present.

Implementation plan: [first executable milestone](docs/implementation/first-executable.md).
Language: [initial slice](docs/specification/initial-language.md), [grammar](docs/specification/grammar-v0.md).
Architecture: [decision register](docs/decisions/README.md), [remaining foundation decisions](docs/decisions/0007-0013-foundation.md).

### Work sequence

- [ ] Bootstrap Cargo project, CI and test fixtures; validate Rust toolchain.
- [ ] Implement source spans, lexer, parser and diagnostics; exercise invalid inputs.
- [ ] Resolve symbols and check concrete types, lexical scope and control flow.
- [ ] Implement typed bytecode, validator and VM, with execution budgets.
- [ ] Integrate check/run CLI and the print intrinsic.
- [ ] Run the complete conformance suite in debug/release and on supported CI platforms.
- [ ] Document installation, examples, constraints and measured results; review the full batch.

These are one connected deliverable, not seven tiny PRs. A coherent working subset may be reviewed separately only if dependencies or review size justify it.

### Current evidence and blockers

No Rust compiler/runtime implementation, test results, benchmarks or cross-platform build artifacts exist yet. Prior research chose a starting architecture but validation is outstanding. The current chat execution environment does not provide rustc or cargo; use a configured coding environment or CI for actual Rust verification.

### Next milestones (not active)

M1: richer types, aggregates and tracing heap; M2: modules and local packages; M3: independent native reference host and validated embedding; M4: tooling, distribution and stabilization. SDK work is separate. Adjust order when evidence demands it.
