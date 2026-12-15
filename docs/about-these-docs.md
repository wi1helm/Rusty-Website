# About these docs
> Status: partly built

## In plain words

This documentation is a map of the project, its decisions, and its remaining work. It should help a new contributor understand the system without having to reconstruct every idea from source code or old conversations.

## How it works

### Folder layout

- [`index.md`](index.md) is the entry point and links to the rest of the documentation.
- [`backend/`](backend/overview.md) and [`frontend/`](frontend/overview.md) explain how the current code works.
- [`development.md`](development.md) explains local setup and test commands; [`operations/`](operations/configuration.md) documents runtime configuration and deployment concerns.
- [`product/`](product/jobbkartan.md) keeps the Jobbkartan vision separate from descriptions of features that exist today.
- [`decisions/`](decisions/0000-template.md) records why important choices were made.
- [`devlog/`](devlog/0000-template.md) records changes and discoveries over time.
- [`glossary.md`](glossary.md) defines project terms.
- [`work-items.md`](work-items.md) is the shared list for bugs, security concerns, decisions to make, and other follow-ups. Link to a detailed report instead of duplicating it.
- [`security/`](security/audit-report.md) and [`backend/api-audit.md`](backend/api-audit.md) hold detailed review and API reference material.

### Two-layer topic pages

Topic pages use two levels of detail:

1. **In plain words** explains what a thing is and why it exists, without assuming frontend experience.
2. **How it works** describes the verified implementation: relevant files, functions, data flow, and edge cases. Use a Mermaid diagram when a flow or structure is clearer as a picture.

Each topic page also has a status (`idea`, `partly built`, `done`, or `needs review`), `Open questions`, and `Related` links. A sparse page with an explicit TODO is better than filling gaps with guesses.

### Pages, decisions, and history

- A **docs page** describes how the project or product works now.
- An **ADR** (architecture decision record) explains why a decision was made and what alternatives were considered. Keep accepted ADRs short and rarely edit them; write a later ADR if a decision changes.
- A **devlog** is a chronological note about what changed, what was surprising, and what is still unknown. It is not a substitute for updating the relevant topic page.

### Links and keeping docs current

Use relative Markdown links so pages work in the repository browser and in local checkouts. For example, a page in `docs/frontend/` can link to `../glossary.md`; a page can link to a source file with `../../static/js/api.js`.

When behavior changes, update the matching docs page, add or update an ADR if the work makes a decision, and add a short devlog note. Start each task by reading [`index.md`](index.md). Verify details against the code or an existing reviewed source; if a fact is unclear, write `TODO: unclear, ask the owner` rather than guessing. Keep code comments sparse and focused on why a non-obvious choice exists, not on restating what the code does.

## Open questions

- TODO: unclear, ask the owner — choose how often the work-items page should be reviewed.

## Related

- [Documentation index](index.md)
- [Work items](work-items.md)
- [ADR template](decisions/0000-template.md)
- [Devlog template](devlog/0000-template.md)