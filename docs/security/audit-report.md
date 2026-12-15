# Rusty-NoName Security & Architecture Review

**Last reviewed:** 2026-12-11 · **Review type:** Source, configuration, and documentation review with local tests and dependency audit. This is not a penetration test or production deployment assessment.

## Executive summary

The most important remaining confirmed gap is that the Compose Redis service has no ACL/password while storing active session identifiers and plaintext invitation codes with invitee emails. Profile updates now apply fields and links atomically, and the addressed email-rate-limit, stale-session, profile-link-limit, and storage-error cases have regression coverage. Distributed onboarding abuse and proxy trust remain deployment/product decisions that local tests cannot settle.

### Verification snapshot

| Check | Result |
|---|---|
| `cargo test --locked` | Passed: 213 tests, 0 failures. |
| `npm run test:js` | Passed: 13 tests, 0 failures. |
| `cargo fmt --all -- --check` | Passed. |
| `cargo clippy --locked --all-targets` | Passed with five warnings: module inception, large `Err` variant, identity operation, collapsible `if`, and items after a test module. |
| `cargo audit --no-fetch` | Scanned 323 dependencies against the local advisory database (1,567 advisories): no known vulnerable crates; two unmaintained-crate warnings remain (`basic-toml 0.1.10`, `chrono 0.4.45`). Refresh the advisory database before release. |
| `bash scripts/integration-test.sh profile-update` | Passed using isolated PostgreSQL, Redis, and S3-compatible services; verified database rollback on a forced link-write failure, 10-link validation, and public persistence. |
| Database-backed member/invitation scenarios, production deployment/proxy review, Docker image build, browser/accessibility checks, concurrency injection | Not run. |

### Priority guide

- **P1:** High-impact exposed weakness requiring action before broad public use.
- **P2:** Meaningful security/data-integrity risk or required pre-production control.
- **P3:** Lower-impact bug, defense-in-depth, testing gap, or product/operations decision.

Priorities are qualitative, not CVSS scores. “Confirmed” means visible in reviewed source/configuration, not exploited in a live system.

## Open findings

### P2 — Compose Redis has no authentication and holds bearer secrets (`AUDIT-014`)

- **Status:** Confirmed for the Compose-defined Redis service; external deployments may differ.
- **Evidence:** `compose.yaml` starts Redis without ACL/password configuration. Redis is not host-published in staging, but shares the Compose network. Session IDs are present in both Redis keys and serialized values. `CachedInvitation` stores the plaintext invitation `code` and invitee `email` in the Redis JSON record in addition to the code hash, so a Redis reader can obtain active invitation credentials.
- **Impact:** A compromised or misconfigured container with Redis access can expose active sessions and may claim pending invitations before invitees do. Payload-only encryption would not hide session IDs in Redis keys.
- **TODO:** Configure Redis ACLs with an app-specific user, isolate it from the public edge, protect backups, and use TLS where traffic crosses trust boundaries. Revisit invitation-code storage/display so codes are minimized or shown only once; treat Redis read access as credential exposure.

### P2 — Distributed account-onboarding automation remains possible (`AUDIT-002`)

- **Status:** Residual pre-production risk; controls are partial by design.
- **Evidence:** Shared IP and canonicalized email budgets run before password hashing and durable writes, but multiple source IPs and email identities can distribute requests.
- **Impact:** Automated registrations can still consume hashing/database resources and create unwanted organizations.
- **TODO:** Decide whether to require email verification, restrict registration, or add abuse monitoring/other anti-automation controls. Do not treat the current per-IP/per-email budgets as sufficient against distributed abuse.

### P2 — CSRF origin validation depends on proxy topology (`AUDIT-018`)

- **Status:** Deployment assumption to validate; no bypass demonstrated.
- **Evidence:** `src/middleware/csrf.rs` derives the expected origin scheme from `x-forwarded-proto` and authority from `Host`. The CSRF code does not itself verify the peer that supplied forwarded headers. `Caddyfile` is a reverse proxy, but deployment access controls were not inspected live.
- **Impact:** Same-origin checks depend on the backend being unreachable directly and the trusted edge sanitizing/overwriting forwarded headers.
- **TODO:** Restrict backend ingress to the trusted proxy, verify proxy header handling and `TRUSTED_PROXY_CIDRS`, and consider a configured canonical origin. Test direct-backend and proxied requests in the deployed topology.

### P3 — Member feature lacks database-backed integration coverage (`AUDIT-022`)

- **Status:** Confirmed coverage gap, not a demonstrated authorization defect.
- **Evidence:** `src/services/member.rs` has unit tests for role policy and cross-organization cases using fakes. `scripts/integration-test.sh` has no member/invitation scenario, so the real PostgreSQL locking, last-owner invariants, and route-to-repository boundary are not exercised by the integration suite.
- **Impact:** Regressions in the transactional authorization checks may pass unit tests that bypass PostgreSQL.
- **TODO:** Add integration cases for owner/admin/recruiter/member permissions, cross-organization IDs, concurrent owner demotion/removal, invitation lifecycle, and role refresh after a change.

### P3 — Login response timing may reveal account existence (`AUDIT-021`)

- **Status:** Plausible side channel from code path; not measured over HTTP.
- **Evidence:** `Authenticator::login` returns immediately when the email lookup finds no member, while a known member reaches Argon2 verification. The HTTP status/message are generic, but work differs substantially.
- **Impact:** A sufficiently controlled observer may distinguish existing from nonexistent accounts by response timing, despite generic errors and request limits.
- **TODO:** Consider performing a dummy Argon2 verification for missing accounts and compare response timing under representative load; preserve generic errors and rate limits.

### P3 — Registration still permits partial account enumeration (`AUDIT-007`)

- **Status:** Mitigated wording, not fully uniform responses.
- **Evidence:** Duplicate email registration returns HTTP 409 with a neutral message, while successful registration returns a created response and session. Email ownership is not verified.
- **Impact:** An observer can distinguish a registered address from a new one by status and behavior.
- **TODO:** Decide whether this tradeoff is acceptable. If account privacy is required, use verification and a more uniform external response; generic wording alone does not resolve it.

### P3 — Sessions cannot be revoked across devices; recovery is absent (`AUDIT-003`, `AUDIT-008`)

- **Status:** Current-session logout is implemented; broader revocation and password recovery are not.
- **Evidence:** `POST /api/auth/logout` deletes the current Redis session and expires the cookie. Sessions default to a 24-hour TTL, configurable through `SESSION_TTL_SECONDS`. No password reset/recovery route or “revoke all sessions” workflow was found.
- **Impact:** A stolen session remains usable until expiry or individual logout. Users who lose a password may lose access if recovery is in product scope.
- **TODO:** Decide recovery requirements; if implemented, use verified delivery, single-use expiring reset tokens, generic responses, rate limits, and session revocation after reset.

### P3 — Concurrent image replacement can orphan objects (`AUDIT-011`)

- **Status:** Plausible race from code order; concurrency was not tested.
- **Evidence:** `src/api/profile/image/image.rs` reads the old key, uploads a UUID object, updates PostgreSQL, then deletes the previously read object. Concurrent uploads can both read the same old key and leave the losing new object unreferenced.
- **Impact:** Orphaned S3 objects and avoidable storage cost; no cross-organization impact was identified.
- **TODO:** Serialize replacement per organization/image type or add safe object reconciliation, with a concurrent-upload test.

### P3 — Mutable infrastructure image tags reduce reproducibility (`AUDIT-016`)

- **Status:** Confirmed configuration concern.
- **Evidence:** Compose uses mutable `postgres:18`, `redis:8`, and `caddy:2` references; RustFS is digest-pinned. The application runtime image uses a mutable Debian suite tag.
- **Impact:** Rebuilds can silently change components and complicate incident reproduction or rollback.
- **TODO:** Pin production images by digest or managed immutable release and update them through a reviewed process with vulnerability scanning.

### P3 — Object-store provisioning is coupled to app startup (`AUDIT-017`)

- **Status:** Least-privilege/design concern; no exploit demonstrated.
- **Evidence:** `S3ObjectStorage::new` checks/creates the bucket and seeds default images. Any `head_bucket` error triggers a create attempt, conflating missing-resource, permission, and network errors.
- **Impact:** Runtime app credentials may require provisioning permissions that normal serving does not need; startup diagnosis is less precise.
- **TODO:** Provision the bucket/default objects separately and narrow runtime credentials to required bucket-scoped operations; distinguish not-found from other failures.

### P3 — Password policy needs an explicit product decision (`AUDIT-023`)

- **Status:** Policy gap, not a demonstrated password-hashing defect.
- **Evidence:** `src/api/validation.rs` currently accepts passwords from 8 to 128 bytes and rejects control characters. No breached-password check is present. Argon2 hashing is used separately.
- **Impact:** Short or commonly compromised passwords remain eligible if users choose them; the actual risk depends on account exposure, rate limits, and product requirements.
- **TODO:** Review minimum length and compromised-password screening with product, add boundary/policy tests, and avoid arbitrary composition rules as a substitute.

### P3 — Authentication failures lack aggregate observability (`AUDIT-025`)

- **Status:** Confirmed observability gap; stale and deleted-member cookies are now expired.
- **Evidence:** `src/auth/middleware.rs` records individual operational errors but does not publish aggregate counts for missing/expired sessions or authentication failures.
- **Impact:** Operators may have limited visibility into authentication abuse or session-store degradation without correlating sensitive identifiers from logs.
- **TODO:** Add privacy-preserving aggregate authentication-failure metrics without logging session IDs or exposing session validity to users.

## Codebase structure review

### Overall assessment

The project is a reasonably clear layered monolith: Axum routes and API handlers sit above application services, which depend on database/cache/object-storage repository traits. `src/main.rs` starts the process, `src/app.rs` wires infrastructure and dependencies, and `src/routes/mod.rs` composes the page and API routers. Domain-oriented modules under `src/auth/`, `src/services/`, and `src/storage/` make the main responsibilities discoverable. There is no structural reason to split this project into services or rewrite its architecture.

### Structure worth keeping

- HTML page routes (`src/routes/`) and state-changing API handlers (`src/api/`) are separated, while both use shared authentication, middleware, services, and repositories. Keep the distinction explicit in route registration and error handling.
- Database, Redis, and object storage are behind repository interfaces, allowing services and most unit tests to avoid binding directly to infrastructure implementations.
- Templates, browser assets, SQL migrations, and operational scripts are separate from Rust application code. The scripts provide isolated integration scenarios alongside the inline Rust and JavaScript unit tests.

### Concrete structural improvements

- `src/app.rs` is 909 lines and combines infrastructure construction, dependency wiring, router setup, and a large inline test module. Extract router-focused tests and, if the wiring continues to grow, split infrastructure initialization from application assembly; keep a single obvious composition root.
- `src/storage/database/postgres.rs` is 743 lines and implements several repository responsibilities in one adapter. Consider moving each repository implementation into the matching `repositories/` module while retaining shared transaction/query helpers in a small common module. This is a maintainability improvement, not a correctness defect by itself.
- There is no Rust `tests/` integration-test tree; the current end-to-end harness is shell-driven and its scenarios omit member/invitation flows (`AUDIT-022`). Keep fast unit tests near modules, but add database-backed tests for cross-module and transaction behavior.
- `docs/database/` contains three versioned ER diagrams (`v1`, `v2`, and `v3`) without a visibly designated canonical artifact. Identify the maintained diagram and label or remove obsolete versions when their history is no longer useful.
- `Context` and its `FromRef` projections are declared in `src/main.rs`, mixing process entry-point code with handler dependency state. If the context grows, move it to an application-state module and group dependencies by domain to reduce the root state’s surface area.

### Maintainability and verification gaps

- The local Clippy run succeeds with five warnings: module inception in `src/api/profile/image/mod.rs`, a large `Err` variant in `src/api/profile/mod.rs`, identity operation in `src/auth/session.rs`, a collapsible `if` in `src/storage/database/postgres.rs`, and items after a test module in `src/routes/workspace/members.rs`. Address warnings deliberately rather than treating a clean exit as a warning-free quality gate.
- Establish CI for Rust/JavaScript tests, formatting, a chosen Clippy policy, and a refreshed dependency audit. Add member authorization/transaction integration coverage and profile/image failure/concurrency tests before relying on those boundaries in production.
- Validate embedded default WebP assets in a build or test; `include_bytes!` checks presence, not that the bytes decode as valid images.
- Keep operational policy close to the relevant configuration: production Redis access/backups, trusted proxy ingress, and database forward-fix/restore procedures need deployment-specific documentation and verification.

## Scope and limitations

- Targeted source review covered application routes, auth/session logic, member services and PostgreSQL operations, Redis invitation/rate-limit/session storage, profile/graph/image handling, migrations, templates and browser JavaScript, dependency manifest/lockfile, Docker/Compose/Caddy, and project documentation; this was not a line-by-line formal verification. A targeted scan found no direct `innerHTML`, `outerHTML`, `document.write`, or `eval` use in project JavaScript; vendor code and runtime behavior are not thereby proven safe.
- `cargo audit --no-fetch` used the local advisory database. Refresh it before release. The two warnings are unmaintained crates, not known vulnerabilities.
- The profile integration scenario exercised local HTTP, PostgreSQL, Redis, and S3-compatible services and injected a link-write failure. Other end-to-end member scenarios, production/staging deployment review, Docker image build, browser/accessibility testing, load testing, and concurrency injection were not performed.
