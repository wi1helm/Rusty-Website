# How the organization profile graph works

An organization profile combines descriptive information with a graph of positions and their connections. The graph gives the profile editor a way to express how positions relate; ELK.js arranges that model for display. ELK is the layout engine, not the source of the graph’s meaning or its persisted data.

## From editor state to a readable graph

The browser represents the graph as `positions` and `connections`. Position cards are rendered first so the browser can measure their actual dimensions. [`frontend/static/js/shared/graph/graph_layout.js`](../../frontend/static/js/shared/graph/graph_layout.js) passes those dimensions and valid connections to ELK.js, requesting a layered top-to-bottom layout with orthogonal edge routing. [`graph_renderer.js`](../../frontend/static/js/shared/graph/graph_renderer.js) applies the returned node positions and draws the connection routes in an SVG layer.

The layout coordinates are calculated for rendering. The stored position model contains position fields and statuses, while connections refer to positions; it does not persist ELK’s screen coordinates. This lets the browser lay out the same relationship model again when card sizes or the viewport change.

```mermaid
flowchart LR
    Data["Positions and connections"] --> Cards["Render and measure cards"]
    Cards --> ELK["ELK layered layout"]
    ELK --> Nodes["Position cards on canvas"]
    ELK --> Edges["Draw orthogonal SVG connections"]
    Data --> Save["Profile JSON request"]
    Save --> Validate["Rust graph validation"]
    Validate --> Persist["Graph repository"]
```

## Save the model, not the drawing coordinates

The profile editor serializes profile fields, positions, statuses, and connections to `POST /api/profile/update`. Browser-side client IDs let cards and their connections refer to each other while editing; the API validates those references and the graph structure before persistence. It also limits graph size, validates status information, rejects cycles and invalid or duplicate connections, and permits location information only on open positions.

When both graph fields are provided with profile fields, the repository operation saves profile details and graph data atomically. This keeps the profile and its graph from being updated as two independent browser actions. ELK’s layout output is not sent in this request.

Open-position status information may include a polygon location and saved map view. The server checks that geometry and view separately from the graph’s node and edge rules; see [A map can be an input, not just a map](location-input.md).

## Source map

- [`frontend/static/js/profile/graph_editor.js`](../../frontend/static/js/profile/graph_editor.js) — editing positions, connections, statuses, and location.
- [`frontend/static/js/shared/graph/graph_layout.js`](../../frontend/static/js/shared/graph/graph_layout.js) — ELK configuration and dimensions.
- [`frontend/static/js/shared/graph/graph_renderer.js`](../../frontend/static/js/shared/graph/graph_renderer.js) — cards, calculated positions, and rendered edges.
- [`frontend/static/js/profile/save.js`](../../frontend/static/js/profile/save.js) — saved profile payload.
- [`src/api/profile/graph.rs`](../../src/api/profile/graph.rs) — graph and location validation.
- [`src/api/profile/update.rs`](../../src/api/profile/update.rs) — combined profile and graph update.
- [`src/storage/database/repositories/graph.rs`](../../src/storage/database/repositories/graph.rs) — persisted graph model and repository interface.