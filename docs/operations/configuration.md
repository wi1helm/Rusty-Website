# Configuration and operations
> Status: partly built

## In plain words

Configuration tells the application where its supporting services are and which runtime policies to use. Keep local secrets out of version control, and review proxy and service settings for the actual deployment rather than copying development assumptions into production.

## How it works

### Application settings

`src/config.rs` reads and validates the application's environment variables. `APP_ENV` accepts `development`/`dev`, `staging`, or `production`/`prod`; `APP_HOST` must be an IP address and `APP_PORT` must be non-zero. `RUST_LOG` is optional and defaults to `info`.

| Variable | Purpose |
| --- | --- |
| `APP_ENV` | Environment name; also controls the session cookie's `Secure` setting |
| `APP_HOST`, `APP_PORT` | IP address and port for the HTTP listener |
| `DATABASE_URL` | PostgreSQL connection URL |
| `CACHE_URL` | Redis connection URL |
| `INVITATION_TTL_SECONDS` | Optional positive invitation lifetime in seconds; defaults to `900` |
| `SESSION_TTL_SECONDS` | Optional positive server-side session lifetime in seconds; defaults to `86400` (24 hours) |
| `S3_ENDPOINT` | S3-compatible API endpoint reachable from the app process |
| `S3_BUCKET` | Bucket used for application objects |
| `S3_ACCESS_KEY`, `S3_SECRET_KEY` | Object-storage credentials |
| `RUST_LOG` | Optional tracing filter; defaults to `info` |
| `RATE_LIMIT_HMAC_KEY` | Required secret of at least 32 bytes, used to HMAC rate-limit identities; keep identical across app instances |
| `TRUSTED_PROXY_CIDRS` | Optional comma-separated proxy IPs/CIDRs allowed to supply `X-Forwarded-For`; empty means use the TCP peer address |
| `ARGON2_MAX_CONCURRENCY` | Maximum simultaneous password hash/verify operations; defaults to `4` and should be benchmarked for the deployment hardware |

The Docker Compose infrastructure additionally needs `POSTGRES_USER`, `POSTGRES_PASSWORD`, and `POSTGRES_DB`. `POSTGRES_PORT` and `REDIS_PORT` optionally change the development host ports (defaults `5432` and `6379`). Keep credentials in local environment files or a secret manager; do not commit them.

### Rate limits

The focused rate-limiting service in `src/services/rate_limiter.rs` owns policy identifiers, HMAC keys, limits, and Redis operations. Route middleware calls it before body deserialization for login, account onboarding, and selected anonymous reads; handlers call it for request-data policies. Every counter counts requests as soon as its check runs: successful logins, invalid passwords, and requests that later fail also consume the applicable budget. Login uses `LOGIN_IP_LIMIT=10` per `LOGIN_IP_WINDOW_SECONDS=60` and `LOGIN_IP_ACCOUNT_LIMIT=5` per `LOGIN_IP_ACCOUNT_WINDOW_SECONDS=300`; the latter combines the resolved source IP and lowercased email, so another IP cannot consume that same counter. There is no email-only login lockout. Registration, join submissions, and invitation-creation requests share `ACCOUNT_ONBOARDING_IP_LIMIT=5` per `ACCOUNT_ONBOARDING_IP_WINDOW_SECONDS=3600` and `ACCOUNT_ONBOARDING_DAILY_IP_LIMIT=20` per `ACCOUNT_ONBOARDING_DAILY_IP_WINDOW_SECONDS=86400`; registration and join submissions also share `ACCOUNT_ONBOARDING_EMAIL_LIMIT=3` per `ACCOUNT_ONBOARDING_EMAIL_WINDOW_SECONDS=3600`. `GET /join` uses the separate `PUBLIC_PAGE_READ_IP_LIMIT=120` per `PUBLIC_PAGE_READ_IP_WINDOW_SECONDS=3600` budget; it does not consume the POST/onboarding budget. Anonymous organization-profile and image reads share `PUBLIC_READ_IP_LIMIT=120` per `PUBLIC_READ_IP_WINDOW_SECONDS=60`; other static pages and authenticated routes do not receive these policies automatically. An exceeded budget returns HTTP 429 with `Retry-After`; Redis failures fail closed with HTTP 503.

All current counters use a **fixed window**: expiry is measured from the first request that creates the counter, and later requests do not extend it. The 24-hour account-onboarding IP budget is therefore a 24-hour expiry window, **not** a calendar-day limit. A **rolling window** would consider requests during the preceding duration; a **calendar window** would reset at a defined boundary such as midnight. Rolling semantics may be revisited if abuse patterns justify the extra complexity; no rolling or calendar window is currently implemented. Checks are atomic individually but are not a single transaction across policies: for example, an IP counter may remain consumed when a later email or daily-budget check rejects, or when a later Redis operation fails.

Rate-limit Redis keys contain only a policy name and an HMAC-SHA-256 digest; raw email addresses are not stored in keys. Login and onboarding email identities are lowercased before their HMAC is computed, so case variants share their respective per-email counters, matching PostgreSQL's case-insensitive account lookup and uniqueness. Do not rotate `RATE_LIMIT_HMAC_KEY` casually: doing so resets active limiter windows.

Organization invitations normalize email addresses by trimming whitespace and lowercasing before comparing or joining an invited member. Organization registration stores the submitted spelling; account uniqueness and login lookup are case-insensitive in PostgreSQL, and rate-limit counters lowercase the submitted email before keying it.

When adding an API or public resource endpoint, explicitly consider authentication, HTTP method, request cost, and abuse potential—not only POST methods. Register anonymous API routes through `rate_limited_api_route` in `src/api/mod.rs` with an `EndpointIpPolicy`; attach `ip_limited` to a public page/resource route when its work warrants an IP budget. For policies requiring request data such as email, call the rate-limiting service from the handler before expensive hashing, database, or external-service work. Add tests for the selected policy and its rejection/failure behavior; do not assume every GET needs the same strict limit. This is a lightweight route-registration convention, not a generic framework.

### Proxy and object storage

For reverse-proxy deployments, set `TRUSTED_PROXY_CIDRS` to only the immediate proxy addresses or networks that connect to the app (for Docker Compose, inspect the Caddy container's network and allow only the relevant subnet). Caddy should be the only public ingress and must append/overwrite `X-Forwarded-For` with the actual client address. Forwarding headers from untrusted TCP peers are ignored; trusting a broad network that clients can join allows IP spoofing. If no proxy CIDR is configured, requests are safely grouped by the direct TCP peer address instead.

Browsers do not connect to object storage directly. Profile HTML uses root-relative `/images/{key}` URLs, served through the app's image proxy, so image requests stay on the same host, port, and scheme as the page. `S3_ENDPOINT` is only used for server-to-storage traffic; configure it to the address reachable from the app process (for example, `http://localhost:9000` for a host-run development app or `http://storage:9000` inside Compose).

## Open questions

- Before production, decide whether email verification, registration restrictions, additional abuse monitoring, or another anti-automation mechanism is necessary. Per-IP and per-email budgets reduce but do not prevent distributed onboarding automation.
- Verify proxy ingress, forwarded-header handling, and service credentials against the deployed topology; local configuration cannot establish those deployment facts.

## Related

- [Development guide](../development.md)
- [Work items](../work-items.md)
- [Security and architecture review](../security/audit-report.md)