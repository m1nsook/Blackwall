# M0 implementation contract and acceptance gates

Status: planned, not implemented.

## Deliverable

From a clean checkout with the documented Rust toolchain, build bwc and execute a .bw source file using a statically checked stack bytecode VM. Deliver meaningful source errors and controlled execution failures. Keep public UX limited to bwc check FILE and bwc run FILE; no binary artifact format, package manager or native API yet.

## Proposed repository layout

Start with one Cargo package containing a reusable library and a thin bwc binary. Use modules for source/diagnostics, lexer, parser, AST, semantic analysis, HIR, bytecode, verification, runtime and host output. Keep tests and examples separate. Split crates only when dependency boundaries or reuse justify it. No empty toolchain packages. Pin a tested stable Rust toolchain and lockfile; initially aim for zero third-party dependencies. Exact versions require actual builds.

## Bytecode contract

An internal module holds typed functions, constants, instruction sequences and source spans; verified module construction is the only entry to the VM. Function signatures specify argument/result types and local slot types. Typed instructions use checked operands and absolute instruction indices for branches. Candidate instructions: push constant, load local, store local, pop, checked integer add/sub/mul/div/neg, concatenate strings, typed equality/compare, boolean not, jump, conditional jump (consumes Bool), call, print and return. Every call consumes arguments left-to-right in declared order and produces one value including Unit. Return consumes exactly one result, discards frame state and resumes the caller; root return ends the invocation. Each frame has isolated locals and an operand-stack base. No reads of uninitialized locals. Scope exit must clear or make inaccessible slots according to a documented strategy; for M0 owned values may be retained until frame return if accounting reflects it. No public opcode numeric encoding.

Verifier: validate function IDs, constant indices, local slots, target indices, signature/type compatibility, stack effects, initialized locals and equal stack shapes/types at control flow joins. Track definite initialization via intersection at joins; require reachable instructions to terminate by explicit return, trap or branch, not fall off. Bound worklist/state size and reject malformed instructions, even structurally invalid unreachable operands. Compiler emits short-circuit branches and explicit Unit return. Tests construct malformed internal modules separately from valid source.

## Boundaries and budgets

Provisional engineering defaults (not performance claims): 1 MiB source, 100k tokens, 128 syntax nesting, 100 diagnostic records, 1 million guest instructions per invocation, 128 guest call frames, 65,536 total operand values and 64 MiB documented guest allocation budget. Treat these as configurable internal defaults; account for locals, constant storage and string buffers within documented scope or explicitly cap them separately. Avoid native recursion for VM calls. Check arithmetic, indices, counters and sizes; use checked allocation where practical. A process may still fail from OOM and these limits are not OS isolation. Verify budget exhaustion and cleanup deterministically.

## Required examples and tests

Run the add/while example from initial-language.md and compare exact stdout (Blackwall newline 3 newline). Add recursion, nested shadowing, forward calls, string escapes/concatenation, left-to-right call evaluation using output, and short-circuit tests. Compile rejection fixtures cover syntax, invalid UTF-8, unknown names, duplicate functions, type mismatches, immutable assignments, invalid main, range errors and missing returns. Runtime rejection fixtures cover divide by zero, all signed overflow edge cases, infinite loops, call-depth exhaustion and host output failure. Verify invalid bytecode rejection independently. Check error category, source span, guest frames and CLI exit code. Test repeated independent VM invocations and failure cleanup.

## Validation commands

Once the Cargo project and CI exist, run cargo fmt --all -- --check; cargo clippy --all-targets -- -D warnings; cargo test; cargo test --release; and a release-mode example invocation through bwc. Record exact commands and results. Configure a bounded CI matrix for Windows, Linux and macOS; no new publishing, release, schedule or deployment workflows. Prefer a single coherent implementation PR with focused commits. Run tests in the environment available and distinguish local results from hosted CI; do not claim all platforms pass before evidence.

## Exit gate

Source-to-execution and all specified semantic negative cases work, diagnostics are usable, guest resource limits are exercised, and applicable checks pass. Explain deviations or missing validation in the PR. Publish no stable API or 1.0 promise. Follow with collections/heap, modules and host integration only once this slice is correct.
