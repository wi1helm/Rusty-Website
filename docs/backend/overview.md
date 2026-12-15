# Backend overview

The Rust server renders HTML pages, exposes JSON and multipart API routes, enforces authentication and request rules, and coordinates database, session-cache, and object-storage operations. Its main boundary is between HTTP handlers and the service/repository code that performs application and storage work.

## How a request reaches storage

At startup, [`src/main.rs`](../../src/main.rs) loads configuration and tracing, then [`src/app.rs`](../../src/app.rs) wires infrastructure and starts the server. [`src/routes/mod.rs`](../../src/routes/mod.rs) combines page routes, API routes, and static assets. API handlers validate input and use services or repository interfaces instead of embedding persistence in route registration.

```mermaid
flowchart TD
    Main["src/main.rs"] --> App["src/app.rs"]
    App --> Router["src/routes/mod.rs"]
    Router --> Handlers["Page and API handlers"]
    Handlers --> Services["src/services/"]
    Services --> Storage["Database, cache, and object storage"]
```

The root router also applies CSRF checks, error normalization, and security headers. Protected routes use the session cookie to find server-side session state before the handler proceeds. The detailed request rules and response shape are described in [the API contract](api-contract.md); endpoint payloads are listed in the [API route inventory](api-audit.md).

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

## Related

- [Frontend overview](../frontend/overview.md)
- [Feature stories](../index.md#feature-stories)
- [API contract](api-contract.md)
- [Configuration and operations](../operations/configuration.md)
- [Glossary](../glossary.md)
- [API route inventory](api-audit.md)
- [Security and architecture review](../security/audit-report.md)