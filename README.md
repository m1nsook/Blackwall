# Blackwall

Blackwall is an independent, general-purpose programming language and toolchain under architectural research and conceptual design.

- Source extension: `.bw`
- Compiler: `bwc`
- Development started: 28 November 2026
- Goal: an operational language implementation during 2027, without a fixed release deadline
- Target: cross-platform, open-source development

## Scope

This repository establishes the language, compiler, execution model, standard library, tooling and general-purpose interoperability foundation. The planned Cyberpunk 2077 SDK will be developed in a separate repository as the first major integration. Game-specific functionality and dependencies do not belong here.

## Project documents

- [Language design charter](docs/vision.md)
- [Initial language slice](docs/specification/initial-language.md)
- [Initial grammar](docs/specification/grammar-v0.md)
- [First executable milestone](docs/implementation/first-executable.md)
- [Active development plan](PLANS.md)
- [Engineering instructions](AGENTS.md)
- [Development roadmap](docs/roadmap.md)
- [Architecture decisions](docs/decisions/README.md)
- [Research and feasibility plan](docs/research/README.md)

## Development principles

Research before implementation. Document significant architectural decisions and alternatives. Verify assumptions through experiments and automated tests. Rust is selected as the primary implementation language. The initial execution backend is a Rust stack-oriented bytecode interpreter ([ADR-0004](docs/decisions/0004-execution-model.md)); its validation remains open. Ordinary memory will be managed automatically, with a tracing collector candidate and separate resource lifetime contracts ([ADR-0006](docs/decisions/0006-memory-management.md)). See [ADR-0003](docs/decisions/0003-technology-stack.md).

## Repository workflow

- `main`: reviewed, stable project state.
- `research/*`: isolated research and feasibility work.
- `feature/*`: individual implementation or documentation changes.
- `fix/*`: corrections.

Use issues to track research questions, architectural decisions, implementation tasks and bugs. Group related work into coherent milestone PRs with focused commits. Use main as the base unless an active integration branch is documented. Review changes and applicable checks before merging.

## Status

Initial architectural contracts selected; first executable milestone planned, not implemented. No compiler or runtime implementation exists yet. Licensed under MIT OR Apache-2.0.

## License

Blackwall is licensed under either the [MIT License](LICENSE-MIT) or [Apache License, Version 2.0](LICENSE-APACHE), at your option. See [contribution guidance](CONTRIBUTING.md) and [ADR-0014](docs/decisions/0014-licensing.md).
