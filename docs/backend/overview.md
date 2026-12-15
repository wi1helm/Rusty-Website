# Backend overview
> Status: partly built

## In plain words

The backend is the Rust server. It serves HTML pages, handles API requests, checks authentication and request rules, and coordinates access to the database, session cache, and object storage.

## How it works

At startup, `src/main.rs` loads configuration and initializes tracing, then `src/app.rs` wires infrastructure and starts the server. `src/routes/mod.rs` combines page routes, API routes, and static assets. Page and API handlers use service and repository layers rather than putting all application and storage work in route registration.

```mermaid
flowchart TD
    Main["src/main.rs"] --> App["src/app.rs"]
    App --> Router["src/routes/mod.rs"]
    Router --> Handlers["Page and API handlers"]
    Handlers --> Services["src/services/"]
    Services --> Storage["Database, cache, and object storage"]
```

The root router also applies request protections such as CSRF checks and security headers. Protected routes use the session cookie to find server-side session state before the handler proceeds.

Organization registration derives its URL slug from the organization name and normalizes it to lowercase ASCII with common diacritics transliterated. If that generated slug is already in use, registration tries one fallback slug with a short random suffix; user-facing slug editing is not currently available. The dashboard still contains placeholder metrics; choose its product direction before replacing them with real data.

### Source map

| Area | Responsibility |
| --- | --- |
| `src/main.rs` | Process entry point and shared application context |
| `src/app.rs` | Infrastructure initialization, dependency wiring, and server startup |
| `src/config.rs` | Environment parsing and runtime policies |
| `src/routes/` | HTML page routes, static files, CSRF checks, and response headers |
| `src/api/` | API handlers and request validation |
| `src/auth/` | Credential authentication, session lifecycle, and protected-request middleware |
| `src/services/` | Application-level composition of repository and storage operations |
| `src/storage/database/` | Database models, repository interfaces, mappings, and PostgreSQL implementation |
| `src/storage/cache/` | Cache interface and Redis implementation for sessions, rate limits, and short-lived invitations |
| `src/storage/object/` | Object-storage interface, S3 implementation, and default images |
| `migrations/` | SQLx schema migrations |

The detailed API contract is in the [API audit](api-audit.md). Configuration and local run instructions are documented separately so this overview can stay focused on the application's structure.

## Open questions

- TODO: Add focused pages for authentication, members, profiles, and storage after the current behavior is traced in code.
- TODO: Document transaction boundaries and failure handling on the relevant feature pages.

## Related

- [Frontend overview](../frontend/overview.md)
- [Glossary](../glossary.md)
- [API audit](api-audit.md)
- [Configuration and operations](../operations/configuration.md)
- [Security and architecture review](../security/audit-report.md)