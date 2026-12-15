# Development and testing
> Status: partly built

## In plain words

This guide covers running the application locally and checking changes. The development helper starts its own PostgreSQL, Redis, and object-storage services, then runs tests before starting the Rust app.

## How it works

### Local development

The development script expects Docker Compose, the Rust toolchain, Node.js/npm at the version pinned in `.nvmrc`, `cargo-watch`, and `setsid`. If you use `nvm`, select the project version from the repository root with `nvm use` (install that version first if needed). Create a local environment file from the tracked example; `.env.dev` is ignored by Git and should contain local-only values:

```sh
cp .env.example .env.dev
./scripts/dev.sh up
```

The script checks that the HTTP port is free, starts PostgreSQL, Redis, and object storage, then uses `cargo watch` to run `npm run test:js`, `cargo test`, and `cargo run` in sequence. It watches `src/`, `frontend/templates/`, `frontend/static/`, `frontend/locales/`, `Cargo.toml`, `Cargo.lock`, and `package.json`, so server-rendered pages and frontend assets reload after edits. Press `Ctrl+C` to stop the app while leaving the development services running. Helpers are available for checking status, viewing logs, and restarting services:

```sh
./scripts/dev.sh status
./scripts/dev.sh logs
./scripts/dev.sh restart
```

**Careful:** `./scripts/dev.sh down` stops the server and removes the development Compose volumes (`down -v`), including local database data. If the HTTP bind address is already in use, set `APP_PORT` in `.env.dev` to an unused port and retry.

### Tests

Run the JavaScript and Rust test suites with:

```sh
npm test
```

For a quick frontend-only check, run:

```sh
npm run test:js
```

Run the isolated integration suite with:

```sh
./scripts/integration-test.sh
```

It requires Docker Compose, Node.js/npm, the Rust toolchain, `curl`, and `python3`. The script uses a unique Compose project and temporary host ports, starts PostgreSQL, Redis, and S3-compatible storage, builds and starts the app, and runs its scenarios. It removes only that project's containers and volumes on exit. The current scenarios cover registration/session behavior, login/access control (including expired sessions), profile updates and link limits, graph persistence/validation, and image uploads with invalid-input cases; member-management and invitation routes are not covered by this integration suite (see finding `AUDIT-022` in the [security and architecture review](security/audit-report.md)).

Run one scenario while iterating:

```sh
./scripts/integration-test.sh registration-session
./scripts/integration-test.sh login-access
./scripts/integration-test.sh profile-update
./scripts/integration-test.sh graph-update
./scripts/integration-test.sh image-upload
```

### Staging and SQLx metadata

The staging helper uses `.env.staging`, which must be created locally. Its `up`, `rebuild`, and `reset` actions run `npm test` first and stop if either test suite fails:

```sh
./scripts/staging.sh up
```

`./scripts/staging.sh reset` removes staging volumes and recreates the environment with fresh data; use it only when that data can be discarded.

`./scripts/sqlx-prepare.sh` refreshes SQLx offline metadata after query or migration changes. It resets the development database first, so do not use it with data you need to keep.

## Open questions

- TODO: unclear, ask the owner — document the recommended deployment workflow separately from these local development helpers.

## Related

- [Configuration and operations](operations/configuration.md)
- [Backend overview](backend/overview.md)
- [Documentation index](index.md)