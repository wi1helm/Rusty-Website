# 0007: Configure server-side session lifetime

**Date:** 2026-12-15  
**Status:** accepted

## Context

Sessions had a fixed 24-hour Redis lifetime. Deployments could not tune the trade-off between user convenience and the duration of a stolen bearer session.

## Decision

Read `SESSION_TTL_SECONDS` as an optional positive integer, defaulting to `86400` seconds. Pass the resulting duration to the session repository for every newly created session; retain the existing default behavior unless an operator explicitly configures a different lifetime.

## Alternatives considered

- Keep a code-only constant: simple, but forces a rebuild to change deployment policy.
- Add multiple cookie and session lifetimes: unnecessary until the application has persistent browser-cookie behavior that needs to differ from server-side expiry.

## Consequences

Operators can tune session expiry without changing application code. The value is validated as positive during configuration loading; existing deployments retain 24-hour expiry by default.