---
sessionId: session-261128-224531-nxf7
---

# Requirements

### Goal
Add a first, deliberately limited organization-membership workflow: a session-protected `/members` page plus manually shared, email-bound invitation codes that create member accounts when redeemed.

### In scope
- Show organization members to signed-in users, including email, existing role, and joined date (`created_at`).
- Let owners and admins create invitations for an email and view pending invitation details and codes; the code must be submitted with the same email to join.
- Add a public join/signup form for email, password, and invitation code. A successful join creates a `member` for the invited organization and signs them in.
- Use expiring, single-use, high-entropy codes and rate-limit invitation issuance and redemption.
- Reject addresses already used by an account; retain the current one-organization-per-email rule.

### Out of scope
No email sending or verification, public join requests, member removal, role changes, ownership transfer, or general/project-wide permission framework. The only new role rule is that `owner` and `admin` may manage invitations; existing actions and permissions remain unchanged.

# Technical Design

### Existing patterns and constraints
- The latest route layout groups endpoints under `src/routes/auth`, `src/routes/organizations`, `src/routes/profile`, and `src/routes/workspace`; APIs are grouped similarly under `src/api`.
- Organization join/signup belongs in its own organization route/API module and template, while the session-protected members management page belongs in the authenticated workspace layout.
- `src/storage/database/data.rs` already defines `OrganizationRole` and member `created_at`; `organization_members` in `migrations/20260821204410_create_organization_members.sql` has `owner/admin/member` roles and a globally unique email.
- Authentication middleware loads the member role but drops it when constructing `AuthenticatedUser` (`src/auth/middleware.rs`, `src/auth/mod.rs`). The `MemberRepository` has no organization member-list or existing-organization member-creation operation yet.
- `src/storage/cache/mod.rs` and `src/storage/cache/redis.rs` currently provide basic get/set/delete and counters, not pending-invite listing or atomic invite operations. `docs/registration-and-verification.md` recommends expanding registration into a focused service when join flows are added and preserving the one-email/one-organization invariant.

### Proposed flow
- Extend the authenticated request context with the loaded `OrganizationRole`; centralize the owner/admin invitation check in the membership/registration workflow rather than repeating role comparisons in handlers.
- Add organization-scoped member listing and member creation to `MemberRepository`/`PostgresDatabase`. Use the existing `created_at` field for the joined date; do not introduce general membership-permission abstractions.
- Add Redis-backed invitation operations with a per-organization pending index and TTL-aware cleanup. Store the generated code retrievably until expiry because owners/admins need to view it again; bind it to the invited email and organization, and consume it only once. Use the existing Redis-backed rate-limiter pattern for issue and redemption attempts.
- Evolve `src/services/registration.rs` into a focused registration workflow for invited-member signup: validate email/code, hash the password, create a `member` for the invitation's organization, and establish a session following the existing organization-creation signup behavior.
- Keep the members page session-protected and organization join public. Only owners/admins see invitation controls and codes; signed-in members can still see the member list. Follow the current route/API module boundaries and authentication/CSRF middleware rather than restoring the removed `protected`/`public` route trees.

### Architecture
```mermaid
graph LR
MembersPage["Protected members page"] --> Auth["Session and role context"]
Auth --> Workflow["Membership and registration workflow"]
Workflow --> MemberRepo["Postgres member repository"]
InviteForm["Owner/admin invite controls"] --> Workflow
Workflow --> Redis["Expiring codes and pending index"]
JoinPage["Public join form"] --> JoinAPI["Rate-limited join endpoint"]
JoinAPI --> Workflow
```

### Files likely affected
- Backend/auth: `src/auth/mod.rs`, `src/auth/middleware.rs`, `src/storage/database/mod.rs`, `src/storage/database/data.rs`, `src/storage/database/postgres.rs`, `src/storage/cache/mod.rs`, `src/storage/cache/redis.rs`, `src/services/registration.rs`, `src/services/rate_limiter.rs`, `src/main.rs`, and `src/app.rs`.
- Routes and UI: `src/routes/workspace`, `src/routes/organizations/join.rs`, corresponding API modules, merged route registration, workspace/organization templates, and matching static assets as needed.

### Security and operational caveats
- This is not email verification: knowing the email address plus a manually shared code does not prove inbox ownership. Anyone who obtains both can attempt to claim the address; codes are also intentionally visible to owners/admins. Keep codes out of logs, restrict their display, generate them with high entropy, expire them, and rate-limit attempts.
- Keeping codes viewable requires retrievable secret material in Redis, rather than storing only a hash as the repository's verification guidance recommends. Treat Redis access and the owner/admin boundary as security-sensitive.
- Redis and PostgreSQL cannot share one transaction. Preserve the global unique-email constraint to prevent duplicate account creation during concurrent redemption, remove the Redis invitation only after successful member creation, and handle stale pending-index entries and database/cache failures explicitly. If Redis loses its data, pending invitations are lost.

# Validation

### Scenarios to verify
- An unauthenticated request to `/members` follows the existing protected-route login behavior; authenticated users see only members and invitations for their own organization.
- The list shows each member's email, role, and joined date. Owners/admins can issue and view pending codes; ordinary members cannot create invitations or retrieve codes.
- A valid email/code pair creates a `member` account in the invitation's organization and establishes a session. Wrong-email, wrong-code, expired, replayed, and already-registered-email attempts do not create an account.
- Concurrent redemption cannot create duplicate accounts; Redis/index expiry, stale entries, unavailable Redis, database failures, and rate-limit responses are handled without leaking codes into logs or exposing invite controls.
- Existing organization creation, login, and unrelated profile permissions continue to behave as before.

# Delivery Steps

### ✓ Step 1: Add role-aware membership and invitation backend
The backend can list members, authorize invitation management, and store expiring email-bound codes in Redis.

- Extend the authenticated user context with the role already loaded by `src/auth/middleware.rs`.
- Add organization-scoped member listing and existing-organization member creation to `MemberRepository` and its PostgreSQL implementation.
- Add Redis invitation storage/index operations for code creation, listing/retrieval, expiry cleanup, and single-use redemption; keep codes bound to organization and email.
- Add focused registration/membership workflow logic for owner/admin authorization, password hashing, member creation, and session creation.
- Extend rate limiting for invitation issuance and join attempts, and test role checks, TTL/index behavior, replay prevention, duplicate email handling, and failure paths.

### ✓ Step 2: Build the protected members management page
Signed-in users can view their organization’s members, while owners and admins can manage pending invitations from `/members`.

- Register `/members` inside the existing authenticated router and follow the `ProfileService`/Askama page pattern.
- Render email, role, and joined date for organization members.
- Add invitation creation and pending-invitation/code display controls only for owners/admins; keep ordinary members read-only.
- Wire the page to the invitation workflow and add route/template coverage for authentication, organization scoping, and role-based visibility.

### ✓ Step 3: Add public invitation join and signup
A recipient can join the invited organization by submitting the invited email, password, and valid code.

- Add a public join page and rate-limited API endpoint, separate from organization creation.
- Validate the email/code pairing and expiry, hash the password, and create the account with the `member` role for the invitation’s organization.
- Preserve the existing unique-email constraint, reject already-registered addresses, and establish a session/redirect after successful signup.
- Test successful join, invalid/mismatched/expired/replayed codes, concurrent attempts, existing-email conflicts, and Redis/PostgreSQL failure handling.

### ✓ Step 4: Integrate membership features with the current application architecture
Resolve the in-progress merge so the membership feature follows the latest route, middleware, authentication, and template layout without losing logout-era improvements.

- Reconcile route, API, and app conflicts; keep organization join in its own organization module and members under the authenticated workspace structure.
- Adapt templates/navigation and CSRF/auth middleware integration to the latest shared layouts and route registration.
- Separate raw join form input from validated join input, following existing API endpoint patterns.
- Update/add regression coverage for routing, authorization, navigation, and join validation, then run `cargo fmt`, `cargo test`, and `cargo clippy`.

### ✓ Step 5: Add logout and membership integration tests
Extend the standalone integration test runner with end-to-end coverage for logout and the invitation-based membership flow.

- Exercise logout using a real session, verify session invalidation and cookie clearing, and confirm the logged-out session cannot access protected pages.
- Exercise member listing and owner/admin invitation creation, then redeem a valid email-bound code and verify the resulting member/session behavior.
- Keep scenarios isolated and compatible with the existing integration environment; run the integration suite and relevant Rust tests.