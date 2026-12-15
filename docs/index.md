# Rusty-NoName documentation

This is the starting point for understanding the project: what it does, how it is built, why choices were made, and what still needs attention.

## Start here

- [About these docs](about-these-docs.md) — how pages, decisions, and work items fit together.
- [Glossary](glossary.md) — project terms in plain words.
- [Backend overview](backend/overview.md)
- [Frontend overview](frontend/overview.md)
- [Development and testing](development.md)
- [Configuration and operations](operations/configuration.md)
- [Work items](work-items.md) — one index for bugs, security concerns, decisions, and follow-ups.

## Product direction

- [Jobbkartan: vision and basic model](product/jobbkartan.md) — the product concept and questions that are intentionally still open.

## Decisions and history

- [Globe wheel intent](decisions/0001-globe-wheel-intent.md) — distinguish zoom from page scrolling over the globe.
- [Globe drawing gesture](decisions/0002-globe-drawing-gesture.md) — keep drawing to one continuous press and close near the start.
- [Position location view](decisions/0003-position-location-view.md) — save and restore the map view for position locations.
- [Contextual help placement](decisions/0004-contextual-help-placement.md) — keep help controls on component frame edges, away from busy content.
- [Organization URL slugs](decisions/0005-organization-url-slugs.md) — normalize generated organization URLs and isolate one collision fallback.
- [Dashboard content](decisions/0006-dashboard-statistics.md) — defer replacing the dashboard mockup until its product direction is ready.
- [Session lifetime configuration](decisions/0007-session-lifetime-configuration.md) — configure server-side session expiry while retaining the 24-hour default.
- [Globe and phone-layout devlog](devlog/2026-12-15-globe-and-phone-layout.md)
- [ADR template](decisions/0000-template.md) — record why a technical decision was made.
- [Devlog template](devlog/0000-template.md) — record how the project got here.

## Project references

- [Project README](../README.md)
- [API audit](backend/api-audit.md)
- [Security and architecture review](security/audit-report.md)
- Database diagrams: [v1](database/Database-ER-Diagram-v1.svg), [v2](database/Database%20Er-Diagram%20v2.drawio.svg), and [v3](database/Databas-ER-Diagram-v3.svg).