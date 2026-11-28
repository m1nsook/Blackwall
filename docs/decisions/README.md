# Architecture decision register

Status: Initial register. No technical choice below is accepted yet.

Record each significant choice in an ADR with context, requirements, alternatives, evidence, decision, consequences, validation and reconsideration conditions. Use status: Open, Proposed, Accepted, Rejected or Superseded. Acceptance requires project-owner approval; link experimental evidence and related issues.

| ID | Subject | Status |
| --- | --- | --- |
| ADR-0001 | Language identity and target audience | Proposed |
| ADR-0002 | Core design principles and minimum executable slice | Proposed |
| ADR-0003 | Compiler implementation language | Open |
| ADR-0004 | Execution model and initial backend | Open |
| ADR-0005 | Type system and inference | Open |
| ADR-0006 | Memory and resource management | Open |
| ADR-0007 | Runtime architecture and lifecycle | Open |
| ADR-0008 | Intermediate representation | Open |
| ADR-0009 | Embedding and foreign function interface | Open |
| ADR-0010 | Error handling and failure semantics | Open |
| ADR-0011 | Concurrency and scheduling | Open |
| ADR-0012 | Security and isolation | Open |
| ADR-0013 | Modules, packages and dependencies | Open |
| ADR-0014 | Licensing and distribution | Open |

## Established project constraints

The language is general-purpose and independent; the Cyberpunk SDK is developed separately. The .bw extension, bwc compiler name, open-source development intention and 2027 functional target are owner requirements, not technology selections.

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
