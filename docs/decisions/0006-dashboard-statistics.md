# 0006: Defer dashboard metrics until product direction is ready

**Date:** 2026-12-15  
**Status:** accepted

## Context

The dashboard currently contains placeholder values for active positions, impressions, profile views, and outbound clicks. Although organization records can support some factual counts, the dashboard's intended purpose and content are not ready to be decided.

## Decision

Do not add dashboard data queries or replace the existing placeholder layout until the product direction for the dashboard is agreed. Avoid introducing frontend changes merely to make the current mockup appear more complete.

## Alternatives considered

- Replace placeholders with partial counts now: premature without knowing whether those counts serve the intended dashboard.
- Add view and click tracking now: requires an instrumentation and privacy decision beyond the current scope.

## Consequences

Dashboard placeholders remain until product direction is established. Any later analytics feature needs data-source validation and privacy review.