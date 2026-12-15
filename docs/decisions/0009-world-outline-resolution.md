# 0009: World outline resolution

**Date:** 2026-12-15  
**Status:** accepted

## Context

The globe uses locally generated Natural Earth land geometry. A previous switch from 10m to 50m reduced the generated world outline from 435,599 points to 58,857 points to lower client-side data and rendering work. The 10m version has not yet been checked in staging.

## Decision

Use Natural Earth 10m land data for the generated world outline and test that version in staging before physical-device validation.

## Alternatives considered

- Keep Natural Earth 50m, which produces a smaller outline but does not match the requested staging test.
- Defer the resolution choice until after staging; this would leave the staging build on the less detailed dataset.

## Consequences

The 10m output contains substantially more geometry (currently 435,599 points versus 58,857 for 50m), increasing the data that the browser must parse and render. Staging startup and mobile-device behavior remain to be verified; this decision does not establish that the 10m dataset performs adequately on every device.