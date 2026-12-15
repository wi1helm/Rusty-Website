---
sessionId: session-261215-170333-2wkl
---

# Requirements

### Overview & Goals
Keep the completed documentation-readiness and English/Swedish localization work, and replace the shared MapLibre renderer with an interactive Canvas 2D spherical globe without losing location-input behavior or geographic accuracy.

### Scope
- Preserve the shared location component and its separate homepage drawing and profile-editor saved-area workflows.
- Render existing geographic data with native Canvas 2D and a spherical projection; do not use MapLibre, WebGL, Three.js, or WebGPU.
- Keep geographic coordinates as the source of truth for drawing, persistence, selection, and editing; preserve existing GeoJSON Polygon payloads, add exact MultiPolygon support for selected landscapes, and do not silently simplify or round vertices to fit storage limits.
- Preserve existing land and Swedish landscape geometry, custom drawing/editing, zoom, rotation, and mobile touch behavior. Per the owner’s decision, use only current data; political country borders are not included because the current assets contain no country-boundary geometry.
- Add click selection for the existing Swedish landscape polygons; persist selected region geometry exactly as geographic GeoJSON rather than simplifying it to fit the current API limits.
- Use level-of-detail filtering/caching so only appropriate geometry is rendered at each view scale; optimize transfer/encoding only where accuracy and data contracts remain intact.
- Update the location-input architecture documentation and relevant work items/decision records based on verified implementation behavior.
- Retain completed localization and search-readiness work; real search remains out of scope.

### Out of Scope
- Search API/data behavior or new search filters.
- Persisting language in an account or translating user-entered profile/organization content.
- Unrelated backend geographic storage changes beyond the agreed exact MultiPolygon support and necessary safe size/vertex limits.
- Inventing or approximating missing country/region boundaries.

# Technical Design

### Current Implementation
- HTML is rendered with Askama from per-route structs such as `src/routes/root/home.rs` and `src/routes/profile/edit.rs`. `templates/base.html` hardcodes `lang="en"`; `templates/workspace/base.html` contains shared English navigation and workspace labels.
- `src/routes/mod.rs` builds the Axum router and installs shared middleware. `src/auth/cookie.rs` and `src/config.rs` define the existing session-cookie conventions and environment security defaults.
- `src/api/error.rs` returns structured error codes alongside English messages and field reasons; `static/js/api.js` and shared form handlers display those strings.
- The existing renderer, generated data, region hierarchy, zoom/LOD behavior, and home/editor adapters have been traced. `world_regions.js` contains only the `jorden` Natural Earth land outline; `landscape_regions.js` adds 25 Swedish landscape polygons at zoom 4, not country boundaries or a `sverige` parent. Region polygons are drawn as fills but have no click-to-select behavior. The profile API accepts a single GeoJSON Polygon ring up to 256 vertices and status JSON up to 10 KB, while landscape geometry is multipart and far larger. The two workflows use the shared renderer for related but distinct jobs.
- JavaScript tests use Node’s built-in runner, and `package.json`’s `npm test` runs both `npm run test:js` and `cargo test`.

### Key Decisions
- Resolve the selected locale on the server from a separate browser-preference cookie. Support `en` and `sv`, validate cookie values, and fall back to English; do not couple language choice to account or session data.
- Use one keyed translation catalog for Askama-rendered copy and browser-side dynamic messages. Render the selected language and correct HTML `lang` on the initial response, then supply the same locale/messages to page JavaScript.
- Keep the API’s stable error codes and existing human-readable fallback fields. Add explicit localization identifiers for user-visible API and field errors so the UI does not translate by matching English prose.
- Replace the MapLibre renderer with native Canvas 2D and a spherical geographic projection; do not silently substitute a flat map or alter geographic boundaries.
- Use the already-declared `d3-geo` dependency for orthographic projection, spherical clipping, and inverse transforms; it writes paths to the native Canvas 2D context and avoids a new renderer implementation dependency.
- Keep rendering/projection separate from selection and workflow logic. Persist and exchange longitude/latitude geometry, never screen pixels; translate pointer locations through the active inverse projection before creating geographic vertices.
- Preserve existing Polygon payloads and add accurate GeoJSON MultiPolygon support for selected landscapes; bound total vertices, polygon count, status size, and request body size to safe values that admit the current maximum (16,680 vertices, about 361 KB). Use geodesic calculations for real-world measurements when applicable rather than screen-space measurements.
- Use only the currently checked-in land and Swedish landscape boundaries. Political country borders are not part of this migration because no such boundary data exists in the project and the owner chose not to add a new source.
- Design LOD as data-driven levels with visibility filtering and bounded caches; do not load or redraw every detailed polygon at global view.
- Remove MapLibre and related assets/dependencies only after verifying they have no other consumers.

### Proposed Changes
Investigate the renderer and data pipeline, then implement the shared Canvas globe and adapt its existing home/editor consumers without merging their business workflows. Retain the current coordinate and backend contracts, add focused geometry/projection/interaction regression tests, remove obsolete MapLibre code only when unused, and document projection, drawing, LOD extension, limitations, and verification evidence.

### Architecture Diagram
```mermaid
graph TD
  Home["Homepage workflow"] --> Shared["Shared Canvas globe API"]
  Editor["Position editor workflow"] --> Shared
  Data["Existing geographic LOD data"] --> Renderer["Canvas 2D spherical projection"]
  Shared --> Renderer
  Renderer --> Canvas["Canvas pixels"]
  Pointer["Pointer/touch input"] --> Inverse["Inverse spherical projection"]
  Inverse --> Geo["Longitude/latitude geometry"]
  Geo --> Home
  Geo --> Editor
  Editor --> API["Existing GeoJSON backend contract"]
```

### Risks
- There are many hard-coded strings across templates, page modules, and API field errors; a catalog-coverage check and route/error tests are needed to prevent English-only gaps.
- The language-setting flow must validate the locale and any return path, and the preference cookie must use secure attributes appropriate to the environment.
- A renderer migration could disrupt intentionally different homepage drawing and saved-location editing; preserve their separate adapters and test both workflows.
- Inverse projection, horizon clipping, polygon wraparound, or back-face handling can create geographically invalid geometry if tested only visually; use coordinate-level tests and preserve existing server validation.
- Canvas 2D avoids WebGL but does not guarantee a map works under all resource/device failures; provide actionable errors and document fallback limitations rather than claiming unsupported device coverage.
- Simplifying, quantizing, compressing, or splitting geometry can alter boundaries; keep source geometry and stored coordinates accurate, and prove any representation optimization is lossless for the intended use.
- Exact saved region selection does not fit the existing single-ring/256-vertex/10-KB profile API limits; do not silently truncate or simplify a selected landscape to make it fit.
- Political country boundaries and an explicit Sweden region are absent from current assets; do not label land outlines as country borders or invent replacement geometry.

# Testing

### Validation Approach
- Add Rust tests for locale parsing/default fallback, cookie setting, and representative rendered routes using English, Swedish, absent, and invalid preferences.
- Add JavaScript tests for locale catalog coverage and localized API/form error rendering, including field-level errors and unknown-key fallback.
- Check that shared templates render the correct `lang` attribute and that the language choice applies to both public and authenticated workspace pages.
- Run `npm test` to execute the JavaScript and Rust suites; retain coverage for existing globe and contextual-help behavior.
- Add tests for forward/inverse spherical projection, hidden-hemisphere clipping, drawing geographic coordinates, and preservation of those coordinates through rotation, zoom, serialization, and reopening.
- Exercise shared globe tests and route/component integration tests for homepage and position editor; run available checks for touch/zoom behavior, while reporting that physical devices and Safari/Chrome browsers were not tested unless actually available.
- Verify MapLibre references/assets/dependencies are removed only if no remaining application consumer exists; run documentation/link and diff checks.

# Delivery Steps

### ✓ Step 1: Triage documentation and verify readiness gaps
The docs distinguish verified follow-ups from unresolved owner decisions, and the next work sequence is explicit.

- Recheck `docs/work-items.md`, `docs/about-these-docs.md`, `docs/frontend/overview.md`, and `docs/frontend/globe-interactions.md` against the cited reports and current source.
- Answer TODO questions only where code or reviewed project material provides evidence; retain owner-dependent items as explicit open questions, using the project’s `TODO: unclear, ask the owner` convention where appropriate.
- Record that homepage search is currently a sample preview and list the product/data questions needed to define a real search slice.
- Record that `static/js/globe/index.js` is shared while `static/js/pages/home.js` and `static/js/profile/graph_editor.js` implement different location workflows; recommend no broad refactor without a verified duplication or defect.

### ✓ Step 2: Add server-resolved locale and browser preference
English and Swedish locales resolve from a validated browser preference and are available to server-rendered pages and browser code.

- Add a shared locale type and keyed `en`/`sv` catalog with English fallback for missing or invalid preferences.
- Add a separate language-preference cookie and same-origin selection flow, reusing the environment-appropriate cookie security conventions in `src/auth/cookie.rs` and `src/config.rs` without coupling it to login sessions.
- Make the selected locale available to Askama route contexts, update `templates/base.html` to render the selected `lang`, and place the selector in shared page chrome so it is available throughout the app.
- Supply the matching catalog/locale to page JavaScript and add Rust tests for locale fallback, selection, and cookie behavior.

### ✓ Step 3: Translate pages and interactive messages
All app pages and dynamic browser feedback display in the selected language, including structured API and field-level errors.

- Translate shared and page-specific copy across the 14 templates, including `templates/workspace/base.html`, authentication, public, workspace, and error templates.
- Update relevant handlers under `src/routes/` to provide translated template data; update page and shared modules under `static/js/` to use catalog keys for dynamic copy.
- Add explicit localization identifiers to API error/message and field-reason data in `src/api/error.rs` and its call sites, preserving stable error codes and existing fallback fields; render localized messages through `static/js/api.js` and shared form handlers.
- Add Node tests for catalog completeness and localized error rendering, and Rust tests for representative public/workspace pages and API error keys.

### ✓ Step 4: Document localization decisions and behavior
The docs explain the implemented locale flow and record the architecture decision and development history.

- Add a focused `docs/frontend/localization.md` page describing supported languages, preference behavior, template/JavaScript data flow, and error localization.
- Update `docs/frontend/overview.md` and `docs/index.md` to link to the new behavior and its supporting documentation.
- Add `docs/decisions/0008-language-selection.md` for the server-resolved cookie/catalog decision and alternatives, plus a concise entry in `docs/devlog/` as required for the behavior change.
- Run `npm test` and verify the docs describe only behavior confirmed by the implementation.

### ✓ Step 5: Refine the shared language selector
The full-page language dropdown becomes a one-click, round flag button fixed at the top-right of every page.

- Replace the select-and-submit control in `templates/base.html` with an accessible button that posts the other supported locale through the existing `/language` flow.
- Style the button in `static/css/base.css` so the same control appears at the top-right across public and workspace pages.
- Update the localization guide and devlog to describe the one-click selector, then run the relevant JavaScript and Rust tests.

### ✓ Step 6: Trace current geographic renderer and contracts
The migration design is grounded in the actual renderer, geographic data formats, interaction adapters, and backend validation.

- Read the current shared globe renderer, homepage and position-editor integrations, globe CSS/tests, generators and generated country/region datasets, and location-input/backend GeoJSON documentation and validation.
- Identify MapLibre-owned rendering versus application-owned selection/drawing/editor behavior, including current projection, coordinate transforms, zoom/LOD, and serialization.
- Search all MapLibre imports/assets/dependency references and establish which are safe to remove; inspect current working-tree edits before touching overlapping files.
- Record concrete migration findings: the renderer has no region click-selection path, country borders/Sweden parent are absent, and exact landscape persistence conflicts with current API limits. The owner chose current data only (no added political border source) and approved exact MultiPolygon persistence for landscape selection.

### ✓ Step 7: Implement the shared Canvas spherical renderer
The shared renderer draws accurate existing geographic features with Canvas 2D and supports globe navigation without a WebGL dependency.

- Implement forward/inverse spherical projection, globe clipping/visibility, Canvas sizing with bounded device-pixel ratio, demand-driven animation, and interaction handling for drag, wheel, and touch/pinch. Use the existing land outline and render landscapes only at their current LOD threshold.
- Reuse existing country and Swedish region coordinates; add an extensible LOD/data interface with visibility filtering and bounded projected-geometry caching.
- Preserve existing mounting API where feasible, and keep renderer mechanics separate from workflow-specific business logic.
- Add unit tests for projection round trips, horizon visibility/clipping, geographic coordinate conversion, and rendering/LOD selection.

### ✓ Step 8: Preserve selection workflows and remove MapLibre
Homepage and profile editing both use the Canvas globe while preserving their existing drawing, selection, editing, and save/restore behavior.

- Adapt homepage and profile-editor integration to the shared Canvas API; keep geometry in real longitude/latitude coordinates, preserve existing Polygon payloads, serialize a selected landscape as its exact MultiPolygon geometry, and remove lossy client-side rounding/simplification in favor of bounded validation.
- Test drawing/selecting/editing, rotation/zoom invariance, save/restore, and representative homepage and editor workflows; use geodesic operations for geographic measurements where applicable.
- Remove MapLibre dependencies, vendored code, and obsolete styles only after confirming there are no other consumers; optimize geometry transfer/storage only where tests demonstrate accuracy and compatibility are preserved.
- Run focused tests first, then the appropriate project test suite and inspect all changed files for regressions.

### ✓ Step 9: Document Canvas globe architecture and validation
The location-input guide explains the implemented rendering, projection, coordinate persistence, LOD extension model, and verified limitations.

- Update `docs/features/location-input.md` and relevant frontend/globe documentation with Canvas architecture, projection and inverse drawing, geographic accuracy, LOD extension, performance choices, and error handling.
- Update work items/ADR/devlog only for decisions and follow-ups verified during implementation; do not state that unperformed mobile browser/device testing passed.
- Run documentation link checks and `git diff --check`; report all known limitations and the exact tests/browsers/devices not covered.

### ✓ Step 10: Fix globe region color continuity
The rendered geographic regions retain their intended colors as the globe rotates across the equator.

- Reproduce the color inversion with a focused renderer-level test and trace color selection through region data, projection, and Canvas drawing.
- Apply the smallest fix that preserves region color identity and geographic geometry; document verified behavior and add a concise devlog note.
- Run focused globe tests and `git diff --check`.