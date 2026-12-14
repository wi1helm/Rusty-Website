# Rusty-NoName
*This documentation is AI generated*

Rusty-NoName is an Axum web application. It renders HTML pages with Askama and uses PostgreSQL, Redis-backed sessions, and S3-compatible object storage.

## Architecture and request flow

At startup, `src/main.rs` loads and validates environment configuration, initializes tracing, and asks `src/app.rs` to construct the application. The app connects to PostgreSQL and runs pending SQLx migrations, connects to Redis and object storage, builds shared handler state, and binds the HTTP listener.

The root router in `src/routes/mod.rs` combines page routes, API routes, and static assets. It also applies CSRF checks to state-changing requests and adds security headers. Protected page and API routers apply authentication middleware: the session cookie identifies a server-side session in Redis, then PostgreSQL resolves the member and organization before the handler runs.

Handlers use repository traits rather than depending directly on PostgreSQL. `ProfileService` combines organization, profile, position, and image data for profile views. Redis and S3 implementations are similarly behind storage interfaces.

### Source map

| Path | Responsibility |
| --- | --- |
| `src/main.rs` | Process entry point and shared Axum `Context` |
| `src/app.rs` | Infrastructure initialization, dependency wiring, and server startup |
| `src/config.rs` | Environment parsing, validation, cookie, rate-limit, and proxy policies |
| `src/routes/` | HTML page routes, static files, CSRF checks, and response headers |
| `src/api/` | Form/API handlers and request validation |
| `src/auth/` | Credential authentication, session lifecycle, and protected-request middleware |
| `src/services/` | Application-level composition of repository and storage operations |
| `src/storage/database/` | Database models, repository interfaces, mappings, and PostgreSQL implementation |
| `src/storage/cache/` | Cache interface and Redis implementation used for sessions, rate limits, and short-lived invitations |
| `src/storage/object/` | Object-storage interface, S3 implementation, and default images |
| `migrations/` | SQLx schema migrations |
| `templates/`, `static/` | Askama templates and browser assets |
| `static/js/api.js` | Shared JSON and multipart API requests |
| `static/js/shared/` | Reusable browser and form helpers |

### Main routes

| Method | Path | Purpose |
| --- | --- | --- |
| `GET` | `/login`, `/registration`, `/organization` | Public HTML pages |
| `GET`, `POST` | `/join` | Join an organization using an invitation code entered manually |
| `GET` | `/{slug}` | Public organization profile |
| `GET` | `/dashboard`, `/profile`, `/members`, `/settings` | Authenticated pages |
| `POST` | `/members/invitations` | Create a member invitation from the members page |
| `POST` | `/members/invitations/{invitation_id}/revoke` | Revoke a pending invitation |
| `POST` | `/members/{member_id}/role` | Change a member's role |
| `POST` | `/members/{member_id}/remove` | Remove a member |
| `POST` | `/api/organizations/registration` | Register an organization and its initial owner |
| `POST` | `/api/auth/login` | Member login |
| `POST` | `/api/auth/logout` | Revoke the current session and clear its cookie |
| `POST` | `/api/profile/update` | Update the authenticated organization's profile (up to 10 links) |
| `POST` | `/api/profile/image` | Upload a profile image |
| `GET` | `/images/{*key}` | Retrieve an image by storage key, including nested keys |

## Configuration

`src/config.rs` requires the following application variables. `APP_ENV` accepts `development`/`dev`, `staging`, or `production`/`prod`; `APP_HOST` must be an IP address and `APP_PORT` must be a non-zero port. `RUST_LOG` is optional and defaults to `info`.

| Variable | Purpose |
| --- | --- |
| `APP_ENV` | Environment name; also controls the session cookie's `Secure` setting |
| `APP_HOST`, `APP_PORT` | IP address and port for the HTTP listener |
| `DATABASE_URL` | PostgreSQL connection URL |
| `CACHE_URL` | Redis connection URL |
| `INVITATION_TTL_SECONDS` | Optional positive invitation lifetime in seconds; defaults to `900` |
| `S3_ENDPOINT` | S3-compatible API endpoint |
| `S3_BUCKET` | Bucket used for application objects |
| `S3_ACCESS_KEY`, `S3_SECRET_KEY` | Object-storage credentials |
| `RUST_LOG` | Optional tracing filter; defaults to `info` |
| `RATE_LIMIT_HMAC_KEY` | Required secret of at least 32 bytes, used to HMAC rate-limit identities; keep identical across app instances |
| `TRUSTED_PROXY_CIDRS` | Optional comma-separated proxy IPs/CIDRs allowed to supply `X-Forwarded-For`; empty means use the TCP peer address |
| `ARGON2_MAX_CONCURRENCY` | Maximum simultaneous password hash/verify operations; defaults to `4` and should be benchmarked for the deployment hardware |

The focused rate-limiting service in `src/services/rate_limiter.rs` owns policy identifiers, HMAC keys, limits, and Redis operations. Route middleware calls it before body deserialization for login, account onboarding, and selected anonymous reads; handlers call it for request-data policies. Every counter counts requests as soon as its check runs: successful logins, invalid passwords, and requests that later fail also consume the applicable budget. Login uses `LOGIN_IP_LIMIT=10` per `LOGIN_IP_WINDOW_SECONDS=60` and `LOGIN_IP_ACCOUNT_LIMIT=5` per `LOGIN_IP_ACCOUNT_WINDOW_SECONDS=300`; the latter combines the resolved source IP and lowercased email, so another IP cannot consume that same counter. There is no email-only login lockout. Registration, join submissions, and invitation-creation requests share `ACCOUNT_ONBOARDING_IP_LIMIT=5` per `ACCOUNT_ONBOARDING_IP_WINDOW_SECONDS=3600` and `ACCOUNT_ONBOARDING_DAILY_IP_LIMIT=20` per `ACCOUNT_ONBOARDING_DAILY_IP_WINDOW_SECONDS=86400`; registration and join submissions also share `ACCOUNT_ONBOARDING_EMAIL_LIMIT=3` per `ACCOUNT_ONBOARDING_EMAIL_WINDOW_SECONDS=3600`. `GET /join` uses the separate `PUBLIC_PAGE_READ_IP_LIMIT=120` per `PUBLIC_PAGE_READ_IP_WINDOW_SECONDS=3600` budget; it does not consume the POST/onboarding budget. Anonymous organization-profile and image reads share `PUBLIC_READ_IP_LIMIT=120` per `PUBLIC_READ_IP_WINDOW_SECONDS=60`; other static pages and authenticated routes do not receive these policies automatically. An exceeded budget returns HTTP 429 with `Retry-After`; Redis failures fail closed with HTTP 503.

All current counters use a **fixed window**: expiry is measured from the first request that creates the counter, and later requests do not extend it. The 24-hour account-onboarding IP budget is therefore a 24-hour expiry window, **not** a calendar-day limit. A **rolling window** would consider requests during the preceding duration; a **calendar window** would reset at a defined boundary such as midnight. Rolling semantics may be revisited if abuse patterns justify the extra complexity; no rolling or calendar window is currently implemented. Checks are atomic individually but are not a single transaction across policies: for example, an IP counter may remain consumed when a later email or daily-budget check rejects, or when a later Redis operation fails.

Rate-limit Redis keys contain only a policy name and an HMAC-SHA-256 digest; raw email addresses are not stored in keys. Login and onboarding email identities are lowercased before their HMAC is computed, so case variants share their respective per-email counters, matching PostgreSQL's case-insensitive account lookup and uniqueness. Do not rotate `RATE_LIMIT_HMAC_KEY` casually: doing so resets active limiter windows.

Organization invitations normalize email addresses by trimming whitespace and lowercasing before comparing or joining an invited member. Organization registration stores the submitted spelling; account uniqueness and login lookup are case-insensitive in PostgreSQL, and rate-limit counters lowercase the submitted email before keying it.

When adding an API or public resource endpoint, explicitly consider authentication, HTTP method, request cost, and abuse potential—not only POST methods. Register anonymous API routes through `rate_limited_api_route` in `src/api/mod.rs` with an `EndpointIpPolicy`; attach `ip_limited` to a public page/resource route when its work warrants an IP budget. For policies requiring request data such as email, call the rate-limiting service from the handler before expensive hashing, database, or external-service work. Add tests for the selected policy and its rejection/failure behavior; do not assume every GET needs the same strict limit. This is a lightweight route-registration convention, not a generic framework.

**Pre-production TODO:** Per-IP and per-email registration and join budgets reduce but do not prevent distributed account-onboarding automation using multiple IP addresses and email addresses. Before production, decide whether email verification, additional abuse monitoring, registration restrictions, or another anti-automation mechanism is necessary.

For reverse-proxy deployments, set `TRUSTED_PROXY_CIDRS` to only the immediate proxy addresses or networks that connect to the app (for Docker Compose, inspect the Caddy container's network and allow only the relevant subnet). Caddy should be the only public ingress and must append/overwrite `X-Forwarded-For` with the actual client address. Forwarding headers from untrusted TCP peers are ignored; trusting a broad network that clients can join allows IP spoofing. If no proxy CIDR is configured, requests are safely grouped by the direct TCP peer address instead.

Browsers do not connect to object storage directly. Profile HTML uses root-relative `/images/{key}` URLs, served through the app's image proxy, so image requests stay on the same host, port, and scheme as the page. `S3_ENDPOINT` is only used for server-to-storage traffic; configure it to the address reachable from the app process (for example, `http://localhost:9000` for a host-run development app or `http://storage:9000` inside Compose).

The Docker Compose infrastructure additionally needs `POSTGRES_USER`, `POSTGRES_PASSWORD`, and `POSTGRES_DB`. `POSTGRES_PORT` and `REDIS_PORT` optionally change the development host ports (defaults `5432` and `6379`). Keep credentials in local environment files or a secret manager; do not commit them.

## Local development

The development script expects a local `.env.dev` file, `cargo-watch`, and Node.js/npm at the version pinned in `.nvmrc`. Copy the tracked example and adjust its values for your setup; `.env.dev` is git-ignored:

```sh
cp .env.example .env.dev
./scripts/dev.sh up
```

This starts PostgreSQL, Redis, and object storage with Docker Compose, then uses `cargo watch` to run `npm test` (JavaScript and Rust unit tests) before starting the Rust app. The tests rerun after each watched file change; integration tests are not part of this loop. Stop the app with `Ctrl+C`; infrastructure helpers are also available:

If startup reports that the HTTP bind address is already in use, set `APP_PORT` in `.env.dev` to an unused port and retry. The development script checks for an existing TCP listener before starting the services.

```sh
./scripts/dev.sh status
./scripts/dev.sh logs
./scripts/dev.sh down
```

The repository pins its Node.js major version in `.nvmrc`. With `nvm`, select it from the project root using `nvm use` (or install that Node.js version another way). Run both the JavaScript unit tests and Rust test suite with:

```sh
npm test
```

For a quick frontend-only check, run `npm run test:js`.

Run the integration tests with:

```sh
./scripts/integration-test.sh
```

This requires Docker Compose, Node.js/npm at the version in `.nvmrc`, the Rust toolchain, `curl`, and `python3`. The script runs `npm test` (JavaScript and Rust tests), starts PostgreSQL, Redis, and S3-compatible storage in a uniquely named Compose project with temporary host ports, builds and starts the app, and runs all scenarios against those services. Scenarios cover organization registration and sessions, login and access control (including expired sessions), atomic profile updates and link limits, graph persistence and validation, and image uploads with invalid-input cases. They do not yet exercise the member-management and invitation routes; see `AUDIT_REPORT.md` finding `AUDIT-022`.

Run just one scenario by name when iterating:

```sh
./scripts/integration-test.sh registration-session
./scripts/integration-test.sh login-access
./scripts/integration-test.sh profile-update
./scripts/integration-test.sh graph-update
./scripts/integration-test.sh image-upload
```

The script removes only that project's containers and volumes on exit; it does not use or modify the development or staging Compose projects.

`./scripts/sqlx-prepare.sh` refreshes SQLx offline metadata after query or migration changes. It resets the development database first, so do not use it with data you need to keep. The staging helper uses `.env.staging`, which must be created locally. Its `up`, `rebuild`, and `reset` actions run `npm test` first and stop if either test suite fails:

```sh
./scripts/staging.sh up
```

## Known limitations and follow-ups

- **Legacy credentials:** Passwords are now hashed with Argon2 and verified against the stored hash. Any accounts created by an earlier plaintext-password implementation will need a password reset or a safe migration before those users can log in.
- **Registration and invitations:** Registering an organization also registers its initial owner and signs that owner in; it does not verify email ownership or whether the organization is legitimate. Organization invitations are short-lived Redis-only records (15 minutes by default), and joining requires a manually entered code plus the invited email. Decide the required anti-automation and organization-verification policies before production; see `AUDIT_REPORT.md` for current risks and follow-ups.
- **Session lifecycle:** Logging out revokes the current session. Sessions otherwise expire after 24 hours; revoke-all-devices and password recovery are not implemented. See `AUDIT_REPORT.md` findings `AUDIT-003` and `AUDIT-008`.
- **Database migration policy:** There are eight SQLx migrations and no down migrations. Decide and document the production rollback/forward-fix policy before relying on migration reverts; see `migrations/README.md`.
- **Developer onboarding:** `.env.example` provides placeholder settings; copy it to a local `.env.dev` or `.env.staging` and replace values as needed. Local environment files remain ignored so real credentials are not committed.
- **API response shape:** API errors use an HTTP status and a JSON body shaped as `{"error":{"code":"invalid-email","message":"Please enter a valid email address."}}`. Login and registration return JSON with a `redirectTo` location on success; protected profile and image updates use `200 OK` or `204 No Content`. Browser forms display API messages inline, while HTML page routes retain their own navigation redirects.
