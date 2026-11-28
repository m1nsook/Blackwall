# Architecture decision register

Status: Active register. See individual ADRs for decision scope and outstanding validation.

Record each significant choice in an ADR with context, requirements, alternatives, evidence, decision, consequences, validation and reconsideration conditions. Use status: Open, Proposed, Accepted, Rejected or Superseded. Technical decisions may be accepted under the owner's delegated authority once their rationale and sufficient supporting evidence are documented; link experimental evidence and related issues. The owner retains final authority over product direction, licensing and releases. Record unresolved validation requirements explicitly.

| ID | Subject | Status |
| --- | --- | --- |
| ADR-0001 | Language identity and target audience | Proposed |
| ADR-0002 | Core design principles and minimum executable slice | Proposed |
| [ADR-0003](0003-technology-stack.md) | Implementation language and technology stack | Accepted (validation pending) |
| [ADR-0004](0004-execution-model.md) | Execution model and initial backend | Accepted (validation pending) |
| [ADR-0005](0005-type-system.md) | Type system and inference | Accepted (validation pending) |
| [ADR-0006](0006-memory-management.md) | Memory and resource management | Accepted (validation pending) |
| ADR-0007 | Runtime architecture and lifecycle | Open |
| ADR-0008 | Intermediate representation | Open |
| ADR-0009 | Embedding and foreign function interface | Open |
| ADR-0010 | Error handling and failure semantics | Open |
| ADR-0011 | Concurrency and scheduling | Open |
| ADR-0012 | Security and isolation | Open |
| ADR-0013 | Modules, packages and dependencies | Open |
| [ADR-0014](0014-licensing.md) | Licensing and distribution | Accepted |

## Established project constraints

The language is general-purpose and independent; the Cyberpunk SDK is developed separately. The .bw extension, bwc compiler name, open-source development intention and 2027 functional target are owner requirements, not technology selections. Ease of use and intelligent, predictable defaults are explicit product requirements; the technical means of achieving them remain open.

## ADR template

- Title and ID
- Status and date
- Context and constraints
- Candidate alternatives
- Evidence and reproducibility
- Decision and justification
- Positive and negative consequences
- Validation criteria
- Conditions for reconsideration
