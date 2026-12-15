# Rusty-NoName technical guide

Start with the feature stories to understand the ideas behind the interface and how those ideas move through the code. Architecture references, decisions, and dated development notes support those stories; they are not the primary explanation of what a feature means.

## Feature stories

- [A map can be an input, not just a map](features/location-input.md) — drawing a geographic area instead of entering an exact address, and how the chooser is reused.
- [Why the Canvas globe can still feel slow](features/globe-performance.md) — the confirmed rendering costs, data sizes, local measurements, and what still needs browser profiling.
- [The search screen is a prototype](features/search-prototype.md) — what the homepage does today and what must be defined before it can return real results.
- [How the organization profile graph works](features/profile-graph.md) — positions, connections, ELK layout, validation, and persistence.
- [From image upload to stored profile image](features/profile-images.md) — upload limits, validation, normalization, and the unresolved WebP rationale.

## Technical foundations

- [Frontend overview](frontend/overview.md) — templates, browser modules, and how page behavior is organized.
- [Backend overview](backend/overview.md) — Axum routes, application layers, and storage boundaries.
- [The API contract](backend/api-contract.md) — request formats, response envelopes, errors, and browser-side handling.
- [API route inventory](backend/api-audit.md) — endpoint-by-endpoint reference.
- [English and Swedish interface](frontend/localization.md) — locale preference, translated UI, and API error identifiers.
- [Development and testing](development.md)
- [Configuration and operations](operations/configuration.md)

## Product and project context

- [Jobbkartan: vision and basic model](product/jobbkartan.md) — product hypotheses, separate from features that are already implemented.
- [Glossary](glossary.md) — terms used across the project.
- [Work items](work-items.md) — known bugs, security concerns, decisions, and follow-ups.
- [About these docs](about-these-docs.md) — how to write and maintain topic-focused technical articles.

## Decisions and history

- [Architecture decision records](decisions/index.md) — why important technical choices were made.
- [Development history](devlog/index.md) — dated notes, kept as a chronology rather than the feature guide.
- [Security and architecture review](security/audit-report.md)

## Project references

- [Project README](../README.md)
- Database diagrams: [v1](database/Database-ER-Diagram-v1.svg), [v2](database/Database%20Er-Diagram%20v2.drawio.svg), and [v3](database/Databas-ER-Diagram-v3.svg).