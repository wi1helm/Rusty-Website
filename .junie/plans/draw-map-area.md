---
sessionId: session-261212-125529-1ikt
---

# Requirements

### Overview & Goals
Allow editors to assign one drawn geographic area to an open position. The editor embeds the existing globe inside the position editor, restores the saved area when reopened, and persists changes only when the organization graph is saved.

### Functional Requirements
- Keep the globe visible beside the information field whenever the open status section is shown; do not require a separate location button.
- Support drawing a new area or replacing the existing one using the current left-drag polygon interaction.
- Show concise drawing instructions within the globe render window and use a contrasting near-black background around the globe, distinct from its blue water.
- Keep the polygon in the editor’s in-memory draft; confirming the position form updates the shared graph draft, and the existing profile Save action writes it. Cancelling the position editor discards that dialog’s unconfirmed changes.
- Reopen an edited position with its saved polygon displayed and editable.
- Keep the geometry in the open status information JSON and include it in the normal graph load/save flow; do not add a location endpoint or separate database lookup.
- Do not add a location map, marker, or visible location details to public position/profile rendering. The profile graph JSON may contain the status JSON, as it does today.

### Scope
- In scope: open-status editor UI, globe mount/restore/get-area integration, local draft handling, graph request validation, and round-trip persistence through the existing JSONB status field.
- Out of scope: public location rendering, search behavior, geocoding, RegionTree registration/IDs, standalone location APIs, migrations, and support for locations on non-open statuses.

# Technical Design

### Current Implementation
- `templates/workspace/profile.html` defines the position dialog and separate status sections; the open section contains the Information textarea.
- `static/js/profile/graph-editor.js` loads and saves per-status drafts, constructs the graph’s position/status objects, and commits them to editor state when the dialog is confirmed. `static/js/profile/save.js` sends the full graph to the existing profile graph API.
- `src/api/profile/graph.rs` validates status information as JSON objects and currently caps each serialized status information value at 10,000 bytes.
- `organization_position_statuses.information` is already JSONB. `PostgresDatabase::replace_graph_by_organization_id()` persists each status information value transactionally, and the graph read path returns it through `ProfileService`; no schema migration or new repository method is required.
- `static/js/globe/globe.js` already draws validated polygon overlays. `static/js/globe/index.js` exposes `mountGlobe()` and a destroy handle, but not an initial area or a way for the editor to retrieve/update the drawn area.

### Architecture Diagram
```mermaid
graph LR
  PositionEditor --> GlobeSelector
  GlobeSelector --> OpenStatusDraft
  OpenStatusDraft --> GraphSave
  GraphSave --> GraphAPI
  GraphAPI --> StatusJSONB
  StatusJSONB --> GraphLoad
  GraphLoad --> PositionEditor
  StatusJSONB --> PublicGraphJSON
```
The public graph may include the status JSON, but public profile rendering does not add a location map or display the polygon.

### Data Contract & Decisions
- Extend the open status `information` object without changing its existing text field: `{ information: string, location?: { type: "Polygon", coordinates: [[[longitude, latitude], ...]] } }`. `location` is absent when no area is selected; other status records must not contain it.
- Persist only the GeoJSON Polygon geometry (one closed outer ring), not a MapLibre Feature, RegionTree point IDs, or a named region ID. A freehand area is independent of the predefined `RegionTree`.
- Drawing changes remain local until the position form is confirmed into the page’s graph draft. The existing profile Save action sends that graph through the API and database transaction; neither drawing nor confirming the position dialog writes immediately.
- Keep the current per-status 10,000-byte limit. Bound/compact the saved polygon to fit within that existing limit and return a clear editor/API validation error rather than silently dropping the area or broadly increasing every status payload limit.
- `ProfileService` currently serializes status information in the profile graph. The location may therefore be present in public graph JSON, but public templates/renderers remain unchanged and do not display or mount a globe for it.

### Proposed Changes
- Extend the globe mount API in `static/js/globe/index.js` and drawing state in `static/js/globe/globe.js` to accept a saved Polygon as its initial overlay and expose the current completed area to the editor. Keep the current draw/pan gestures, rendering, and geometry validation.
- Keep the globe panel visible within the open status section in `templates/workspace/profile.html`, with concise drawing instructions inside the map frame. In `static/js/profile/graph-editor.js`, mount/resize it when the position editor opens and destroy it when the editor closes. Use a dark backdrop distinct from the ocean color.
- Track the selected Polygon in the open status draft alongside the existing information text. On edit, initialize it from the stored status JSON; on a completed new drawing, replace the draft area; on the position form’s confirmation, include it in the open status `information` object. Preserve that draft while switching status sections, and discard it if the outer form is cancelled.
- Validate the submitted location in `src/api/profile/graph.rs`: accept only the documented GeoJSON Polygon shape on an open status, require finite in-range coordinates, a closed ring with at least three distinct vertices and non-zero usable area, and enforce the existing serialized-size limit. Keep DB persistence through the current `GraphRepository` JSONB status path.

### Risks
A hand-drawn polygon can exceed the current 10,000-byte status limit. Keep geometry bounded/compact, surface a clear error if it cannot fit, and test that saving never silently loses an area. Existing public graph JSON includes status information; this plan intentionally adds no public visual rendering, but does not hide the JSON field from that payload.

# Testing

### Validation Approach
- Add or extend Node tests for loading an existing area into the globe, retrieving/replacing a completed area, and preserving the editor’s open-status location draft through status changes and position edits.
- Add Rust API validation tests for valid open-status geometry, legacy status JSON without a location, rejection on a non-open status, malformed/unclosed/out-of-range geometry, and oversized status information.
- Run `npm run test:js`, relevant Rust tests (including `cargo test` for the graph API validation), JavaScript syntax checks, and `git diff --check`.
- Verify the editor round trip when a browser is available: draw, confirm the position and save the graph, reopen and edit the area, cancel without changing stored data, and confirm the public position view shows no location UI.

# Delivery Steps

### ✓ Step 1: Add the embedded location globe to the open-status editor
The open-status information section can reveal an embedded globe that restores and returns a completed Polygon.
- Add the location action and globe container to the open section in `templates/workspace/profile.html`; do not add controls to closed, archived, or filled sections.
- Extend `static/js/globe/index.js` and `static/js/globe/globe.js` with initial-area and current-area access for the existing drawing source, while retaining the home globe’s current behavior.
- Connect the panel lifecycle in `static/js/profile/graph-editor.js`: reveal before mounting, resize after reveal, and destroy the editor map when the position dialog closes.
- Keep the selected area in editor memory only at this stage; do not issue a separate save request.

### ✓ Step 2: Round-trip the location through the position editor draft
An editor can add, replace, reopen, or cancel an open position’s area without losing the text or other status drafts.
- Extend open-status draft load/save handling in `static/js/profile/graph-editor.js` so `location` is a sibling of the existing `information` text in the status JSON object.
- Initialize the embedded globe from the selected position’s stored Polygon, and copy a newly completed Polygon back to the draft before the outer position form is confirmed.
- Preserve the open-status location while switching to another status; discard uncommitted changes when the position dialog is cancelled.
- Add focused JS tests for geometry restoration and status-draft behavior, including legacy records with no location.

### ✓ Step 3: Validate and persist location with the existing graph save
A valid open-status Polygon is accepted by the graph API, saved in the existing JSONB status record, and returned on the next graph load without adding public location UI.
- Extend validation and tests in `src/api/profile/graph.rs` for the GeoJSON Polygon contract, open-status-only rule, coordinate validity, and existing 10,000-byte cap.
- Keep `PostgresDatabase::replace_graph_by_organization_id()` and its transaction as the persistence path; add no location table, migration, or endpoint.
- Verify the full graph save/load path retains the polygon and that public position rendering still has no globe or displayed area.
- Run the JavaScript suite, relevant Rust tests, syntax checks, and whitespace validation.

### ✓ Step 4: Keep the editor globe visible and clarify drawing guidance
The globe is always visible while editing an open position, without a location toggle, and its backdrop contrasts with the blue ocean.
- Remove the location button and collapsed-panel behavior while retaining the open-status-only globe.
- Put short left-draw/right-pan/scroll guidance inside the globe frame and try a near-black surrounding background.
- Preserve existing restore, draft, resize, and cleanup behavior; run focused tests and syntax/whitespace checks.