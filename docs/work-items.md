# Work items
> Status: needs review

## In plain words

This is the one place to find known bugs, security concerns, testing gaps, decisions, and other follow-ups. Some entries are confirmed configuration or coverage gaps; others are risks that still need measurement or a product decision, not proven exploitable bugs.

## How it works

The items below are summarized from the [security and architecture review](security/audit-report.md), last reviewed on 2026-12-11. Their status reflects that report, not a fresh verification for this documentation pass. Read the linked report before acting, and update this list when an item changes or is closed.

| ID | Priority / type | Open work | Status in source review |
| --- | --- | --- | --- |
| `AUDIT-014` | P2 · Security | Add app-specific Redis ACLs, protect backups, review TLS/isolation, and minimize stored/displayed invitation secrets. | Confirmed for Compose Redis, which holds active session identifiers and invitation codes/emails. |
| `AUDIT-002` | P2 · Abuse prevention | Decide whether to require email verification, restrict registration, or add other anti-automation controls. | Residual risk; registration does not verify email ownership or organization legitimacy, and rate limits are partial controls. |
| `AUDIT-018` | P2 · Deployment security | Validate proxy ingress and forwarded-header handling; consider a configured canonical origin and test direct/proxied requests. | Deployment assumption; no bypass demonstrated. |
| `AUDIT-022` | P3 · Test gap | Add database-backed member/invitation tests, including permissions, cross-organization IDs, concurrent owner changes, and invitation lifecycle. | Confirmed integration-coverage gap. |
| `AUDIT-021` | P3 · Authentication | Measure login timing for known and unknown accounts; consider dummy password verification while preserving generic errors and rate limits. | Plausible side channel; not measured over HTTP. |
| `AUDIT-007` | P3 · Privacy decision | Decide whether account privacy requires more uniform registration behavior, verification, or another mitigation. | Registration responses still differ; impact is a product/privacy tradeoff. |
| `AUDIT-003`, `AUDIT-008` | P3 · Product / account recovery | Decide whether password recovery and revocation of all sessions are in scope; define secure token and session-revocation behavior if added. | Sessions default to 24 hours and the lifetime is configurable; current-session logout exists, but recovery and revoke-all are not implemented. |
| `AUDIT-011` | P3 · Reliability | Serialize concurrent image replacement or reconcile orphaned objects, with a concurrent-upload test. | Plausible race; concurrency not tested. |
| `AUDIT-016` | P3 · Operations | Pin production infrastructure images to immutable releases or digests and update them through review. | Mutable image tags are present in configuration. |
| `AUDIT-017` | P3 · Least privilege | Provision buckets/default objects separately and narrow runtime object-storage permissions; distinguish missing buckets from other failures. | Startup provisioning is coupled to app credentials. |
| `AUDIT-023` | P3 · Product / authentication | Review password-length and compromised-password policy, then add policy-boundary tests. | Policy decision remains open; Argon2 hashing is implemented. |
| `AUDIT-025` | P3 · Observability | Add privacy-preserving aggregate authentication-failure metrics without logging session IDs. | Confirmed observability gap. |

### Additional known limitations

| Area | Current limitation | Follow-up |
| --- | --- | --- |
| Legacy credentials | The current verifier accepts Argon2 password hashes; plaintext or malformed historical values fail as invalid credentials. | If accounts from the earlier plaintext-password implementation still exist, decide on a safe migration or password-reset path before carrying them forward. See [`src/auth/password.rs`](../src/auth/password.rs). |
| Database migrations | There are eight SQLx up-migrations and no paired down-migrations. | Decide and document the development/production rollback, forward-fix, and backup/restore policy. See [`migrations/README.md`](../migrations/README.md). |
| Location input when the globe fails | Both workflows still depend on Canvas 2D and local geographic data; failure blocks location input and there is no non-map alternative. | Specify and implement a non-map fallback for actual rendering/data failures; the interaction remains undecided. See [location input](features/location-input.md#when-the-globe-cannot-start). |
| Phone layout and globe input | The new Canvas renderer uses the checked-in 10m data, but staging and mobile behavior have not been verified. | Test Canvas startup, drag/pinch navigation, landscape selection, drawing, and save/restore in staging and on a phone; test page/dialog scrolling on desktop inputs. See [globe interactions](frontend/globe-interactions.md). |
| Globe frame performance | Canvas 2D still performs spherical projection, clipping, and path construction on the main thread. Display LOD reduces point work, but the latest Node mock-context run records about 11 ms median and 17 ms p95 path preparation on the development machine, before browser painting; results vary between runs. | Profile in desktop and mobile browsers at the affected viewport/device-pixel ratio; identify whether path generation, Canvas painting, data parsing, or memory is the limiting factor before selecting the next optimization. See [globe performance](features/globe-performance.md). |

### Engineering follow-ups

Organization slug generation now has a single replaceable fallback for a generated-slug conflict, and server session lifetime is configurable. Dashboard statistics remain deferred until the dashboard's product direction is ready:

- Dashboard: decide what useful, trustworthy information belongs there before replacing the current placeholder metrics.
- Test organization: move the application router tests from the inline `#[cfg(test)]` module to a sibling file after the surrounding app cleanup is done. See `src/app.rs`.

## Open questions

- TODO: unclear, ask the owner — confirm which follow-ups should be prioritized and assigned; the linked report's findings are not current commitments or target dates.
- TODO: Add product ideas here only when they become actionable; keep exploratory concepts in [the Jobbkartan vision](product/jobbkartan.md).

## Related

- [Security and architecture review](security/audit-report.md)
- [API audit](backend/api-audit.md)
- [Documentation index](index.md)