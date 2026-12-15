# About these docs

The documentation is organized around enduring ideas and technical behavior, not around the day a change happened. A reader should be able to start with a feature question—such as how a person describes a location—and follow its data through the browser, API, and storage without reconstructing the story from commit dates.

## Write a technical story

A useful feature article explains a specific thing from the reader's point of view:

1. Start with the problem or idea the feature addresses and why the project uses this approach.
2. Follow the data or interaction through the relevant parts of the system. Include a diagram when it makes the flow easier to see.
3. Explain important constraints, validation, failure behavior, and trade-offs, connecting them to the reason they matter.
4. Separate what is implemented from a prototype, a product hypothesis, or an unresolved decision.
5. Link to the source files and tests that establish the details.

Use the structure that best tells the story. Pages do not need a mandatory status field or repeated “In plain words / How it works” sections. When the reason for a limit or technology choice is not recorded, explain the observable behavior and write `TODO: unclear, ask the owner` for the missing rationale.

## Where information belongs

- [`features/`](features/location-input.md) holds cross-layer explanations of user-visible features and their implementation.
- [`frontend/`](frontend/overview.md) and [`backend/`](backend/overview.md) explain the application structure; focused feature articles carry the deeper behavior.
- [`product/`](product/jobbkartan.md) holds concepts and hypotheses, clearly separated from shipped behavior.
- [`decisions/`](decisions/0000-template.md) records the context, alternatives, and rationale for an accepted technical choice. Keep an ADR short; add a new record if the decision changes.
- [`devlog/`](devlog/index.md) preserves dated changes and discoveries. It is history, not the current feature guide.
- [`backend/api-audit.md`](backend/api-audit.md) and [`security/`](security/audit-report.md) provide inventories and review evidence.
- [`work-items.md`](work-items.md) lists actionable follow-ups; link to a feature article or audit rather than duplicating its explanation.
- [`development.md`](development.md) and [`operations/`](operations/configuration.md) cover setup, testing, configuration, and deployment.

## Keep articles trustworthy

Use relative Markdown links so pages work in the repository browser and local checkouts. Link source paths from `docs/` with the appropriate relative prefix. Verify implementation claims against source or reviewed project material. If the evidence does not answer a question, retain it as `TODO: unclear, ask the owner` instead of guessing.

When behavior changes, update its feature article, add or update an ADR if the change makes a decision, and add a short dated devlog note. Start documentation work from [`index.md`](index.md).

## Related

- [Technical guide](index.md)
- [Work items](work-items.md)
- [ADR template](decisions/0000-template.md)
- [Devlog template](devlog/0000-template.md)