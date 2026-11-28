# Blackwall

Blackwall is an independent, general-purpose programming language and toolchain under architectural research and conceptual design.

- Source extension: `.bw`
- Compiler: `bwc`
- Development started: 28 November 2026
- Goal: an operational language implementation during 2027, without a fixed release deadline
- Target: cross-platform, open-source development

## Scope

Part I establishes the language, compiler, execution model, standard library and interoperability foundation. Part II develops a standalone SDK for Cyberpunk 2077 as the first major application. Game-specific functionality belongs to the SDK, not the core language.

## Development principles

Research before implementation. Document significant architectural decisions and alternatives. Verify assumptions through experiments and automated tests. No implementation language, execution backend or memory model has been selected yet.

## Repository workflow

- `main`: reviewed, stable project state.
- `develop`: ongoing integration and development.
- `research/*`: isolated research and feasibility work.
- `feature/*`: individual implementation or documentation changes.
- `fix/*`: corrections.

Use issues to track research questions, architectural decisions, implementation tasks and bugs. Review changes before merging into the stable branch.

## Status

Research phase; no compiler or runtime implementation exists yet. Licensing terms remain to be selected.
