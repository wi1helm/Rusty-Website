# A map can be an input, not just a map

An exact street address is not always the most useful or comfortable way to describe a location. Rusty-NoName lets a person draw a geographic area: the shape itself becomes input the application can carry forward, rather than a pin that claims to identify one precise point. The product concept treats an area as an approximation of geographic context, not a statement that every point inside it is equally relevant. See [Jobbkartan’s basic model](../product/jobbkartan.md#describe-areas-instead-of-requiring-exact-addresses) for the broader idea.

## One map engine, two different jobs

The shared [`mountGlobe`](../../frontend/static/js/globe/index.js) engine supplies Canvas 2D globe navigation, landscape selection, area drawing, and GeoJSON geometry. It projects real longitude/latitude coordinates onto an orthographic sphere and uses the inverse projection to turn pointer positions back into geographic coordinates. The renderer uses [`d3-geo`](../../package.json) for spherical clipping and path generation on the native Canvas context; it does not use WebGL or MapLibre. Reusing the engine does not make the homepage and position editor the same workflow.

On the homepage, [`frontend/static/js/pages/home.js`](../../frontend/static/js/pages/home.js) mounts the map in drawing mode and enables the next stage when an area has been selected. The shape stays in the mounted browser component. The current homepage flow does not submit it to a search endpoint; the page proceeds to a sample preview instead.

In the organization profile editor, [`frontend/static/js/profile/graph_editor.js`](../../frontend/static/js/profile/graph_editor.js) mounts a location editor for an open position. That workflow loads and edits the position’s saved area and map view. The profile save request includes the position status information, and the server persists those fields as part of the organization graph. Other position statuses cannot carry location data.

```mermaid
flowchart LR
    Person["Person draws an area"] --> Map["Shared map engine"]
    Map --> Geometry["GeoJSON Polygon or MultiPolygon"]
    Geometry --> Home["Homepage: local prototype state"]
    Geometry --> Profile["Open position: saved in profile graph"]
    Home --> Preview["Sample preview; no search request"]
    Profile --> API["POST /api/profile/update"]
    API --> Validate["Server validates geographic geometry and status"]
    Validate --> Store["Graph repository"]
```

The map’s job is to make the location easy to describe. It is not a real search engine, address lookup, or accessibility calculation by itself. Search behavior and geographic data remain separate product and backend decisions; the current boundary is described in [The search screen is a prototype](search-prototype.md).

## Why movement can still feel slow

Canvas removes the WebGL requirement, but each view change still projects and clips the visible geographic paths on the CPU. The renderer now uses display-only LOD data while moving and defers the full world outline until zoom 7 while idle; exact landscape coordinates remain available for selection and saving. The data sizes, local path-generation timing, known limits, and next profiling steps are described in [Why the Canvas globe can still feel slow](globe-performance.md). Its Node mock-Canvas timing is not evidence of performance on a real browser or phone.

## Geographic detail and region selection

At global and interactive views, the renderer uses a display LOD derived from the existing Natural Earth land outline; the full outline is used at zoom 7 or closer while idle. Simplification is accepted only when a ring keeps its source spherical winding; otherwise that ring uses its original source points. This prevents a polar land ring such as Antarctica from being interpreted as the complementary ocean area. At regional zoom, the existing 25 Swedish landscape polygons become visible and can be clicked to select the exact landscape geometry. These checked-in shapes are not political country borders; the project has no country-boundary dataset, and no new boundary source was added. The hierarchy currently has a global land level and a Swedish landscape level, not a country or city level. New levels should be added as verified geographic data and connected through the existing region tree/visibility thresholds, rather than approximated in the renderer.

A custom-drawn area remains a GeoJSON `Polygon`. Selecting a multipart landscape produces a GeoJSON `MultiPolygon`, keeping each checked-in boundary point in longitude/latitude coordinates. The renderer may reorient a temporary geometry copy for D3’s spherical path convention and uses Canvas’s nonzero winding fill. These display operations do not rewrite saved coordinates.

## When the globe cannot start

Both location workflows still depend on the globe for drawing or selecting an area. The Canvas implementation removes the WebGL requirement, but unavailable Canvas 2D rendering or geographic data can still block input; there is no alternate way to enter a location. A non-map fallback remains a follow-up, and its interaction has not been specified: `TODO: unclear, ask the owner`.

## The saved shape is constrained data

The profile API accepts a GeoJSON `Polygon` or `MultiPolygon` for an open position. Polygon rings must be closed, use valid longitude and latitude values, contain at least three distinct vertices, enclose nonzero spherical area, and avoid self-intersections. MultiPolygons currently support one exterior ring per polygon, with 20,000 total vertices and at most 128 polygons; location/status JSON is limited to 512 KiB, and the graph-update request body to 16 MiB. The browser does not round or simplify a selected region to fit these limits. A saved map view contains a center and zoom, validated alongside its location. These checks are in [`src/api/profile/graph.rs`](../../src/api/profile/graph.rs); they apply to persisted profile locations, not the homepage’s local preview.

The selector also has interaction rules that make drawing usable without turning every wheel gesture into a zoom. See [Map input interactions](../frontend/globe-interactions.md) for drawing completion, wheel behavior, and saved-view restoration.

## Source map

- [`frontend/static/js/globe/index.js`](../../frontend/static/js/globe/index.js) — shared mounting API and area state.
- [`frontend/static/js/pages/home.js`](../../frontend/static/js/pages/home.js) — homepage drawing and prototype progression.
- [`frontend/static/js/profile/graph_editor.js`](../../frontend/static/js/profile/graph_editor.js) — position editor integration.
- [`src/api/profile/graph.rs`](../../src/api/profile/graph.rs) — server-side location and view validation.
- [Position location view decision](../decisions/0003-position-location-view.md) — why saved positions restore their map view.