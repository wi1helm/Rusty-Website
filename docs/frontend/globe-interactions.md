# Map input interactions: drawing, scrolling, and saved views

The map is a location input as well as a visual surface. This article focuses on interaction mechanics: how drawing closes, how wheel input is interpreted, and how a position editor restores its saved view. For the feature model and where the chooser is reused, see [A map can be an input, not just a map](../features/location-input.md).

## How it works

`frontend/static/js/globe/index.js` loads the shared Canvas component in `frontend/static/js/globe/canvas_globe.js`. `d3-geo` supplies an orthographic spherical projection, clipping, path generation, and inverse projection; paths are rendered to the browser’s native Canvas 2D context. Drag rotates the view, wheel and pinch zoom smoothly, and the renderer limits device-pixel ratio and canvas dimensions. It draws a generated 60,354-point world LOD and an 8,959-point landscape LOD during movement; exact landscape source geometry remains available for hit testing and saving. The full 435,599-point world outline is loaded only at zoom 7 or closer while idle. Spherical-cap bounds avoid drawing fully hidden rings. No MapLibre or WebGL context is used.

The controller zooms only when the pointer is over the visible globe surface, no area is selected, and no recent page scroll or drawing has indicated another intent. Globe wheel zoom changes the zoom level around the view center. Wheel scrolling uses half of the converted delta and targets the nearest scrollable ancestor (such as the position editor dialog); when none exists, it scrolls the page. Ctrl/Cmd-wheel remains browser-controlled; Shift-wheel preserves horizontal scrolling. The conversion and cooldown are covered by `frontend/static/js/globe/wheel_action.test.js` and `frontend/static/js/globe/wheel_zoom.test.js`.

```mermaid
flowchart TD
    Wheel[Wheel input over globe] --> BrowserZoom{Ctrl or Cmd held?}
    BrowserZoom -->|Yes| Browser[Browser handles zoom]
    BrowserZoom -->|No| Intent{Area selected, recent scroll, or outside surface?}
    Intent -->|Yes| Page[Scroll nearest layer at half delta]
    Intent -->|No| Globe[Zoom globe]
```

In draw mode, each area is one continuous primary-pointer gesture. Releasing, canceling, or losing pointer capture before closure discards the whole draft. A valid area closes automatically within 48 CSS pixels of its starting point only when the pointer is moving back toward it (within 45 degrees); no release or double-click is needed to finish it. In navigation mode, clicking a visible Swedish landscape selects its exact multipart boundary; drawing mode remains available for a custom area. While an area remains selected, unmodified wheel input scrolls its nearest scrollable ancestor rather than zooming the globe. Position editors save the map center and zoom alongside the open-position Polygon or MultiPolygon and restore that view when editing; older areas without a saved view are fitted to the map. Search globes do not persist a view. Position drawing guidance and homepage location-chooser guidance use the shared `?` control straddling the left edge of the map frame; another click or Escape dismisses the message. The toolbar offers navigation/drawing modes, Undo, and Clear where those actions apply.

The homepage and position editor both use the shared `mountGlobe` engine from [`frontend/static/js/globe/index.js`](../../frontend/static/js/globe/index.js) and shared contextual-help behavior. Their workflows remain distinct: [`frontend/static/js/pages/home.js`](../../frontend/static/js/pages/home.js) uses an area to advance a search preview, while [`frontend/static/js/profile/graph_editor.js`](../../frontend/static/js/profile/graph_editor.js) mounts the editor’s saved geometry and view in a dialog and captures them for the position. Drawing stores geographic coordinates; rotating or zooming changes only the view, and pointer input is inverse-projected before it becomes geometry. The renderer orients temporary render copies for D3’s spherical path convention, leaving stored GeoJSON coordinates intact.

Phone styles are the default. The workspace navigation wraps instead of forcing one long row, and the graph toolbar wraps within its container with extra top clearance for narrow layouts. Wider graph sizing remains in `frontend/static/css/components/graph.css`; workspace navigation is in `frontend/static/css/pages/workspace.css`.

## Startup size and mobile compatibility

The globe uses local geographic data, not remote tiles. The world-outline generator at [`scripts/earth/generate-world-data.mjs`](../../scripts/earth/generate-world-data.mjs) uses Natural Earth 10m land data and currently generates 435,599 source points; the 25 Swedish landscapes are separately generated from the existing regional data. Generated render-only LOD files reduce the number of points sent through the ordinary draw path without changing source geometry used for selection or persistence. The renderer uses zoom thresholds and visible-region bounds and does not add political country outlines because none are present in the chosen assets. Canvas removes the WebGL dependency but does not guarantee success on every device: Canvas 2D can be unavailable, and local data parsing, spherical path generation, and painting can still consume time and memory. The localized error reports Canvas/data initialization failures; it is not an alternate location-input method. The remaining fallback gap is tracked in [Location input](../features/location-input.md#when-the-globe-cannot-start).

The location status pill allows long errors to wrap on narrow screens. A local Node mock-context diagnostic measures JavaScript path preparation only; it is not a browser benchmark. Canvas performance, Safari/Chrome behavior, staging, and physical-device behavior have not been verified. Test startup, drawing, selection, zoom/rotation, and save/restore in staging and on phones; the previous WebGL-specific checks no longer apply. See [Globe performance](../features/globe-performance.md) for the diagnostic and likely cost centers.

## Open questions

- Check the 50% page-scroll factor, 48-pixel close radius, and 45-degree closure direction on a mouse, trackpad, and touch device; adjust only if real use shows any of them is too strong or too forgiving.
- Manually verify the profile page and graph at narrow phone widths, including 320px, because CSS unit tests do not detect visual clipping.
- Test the 10m Canvas globe in staging, then verify the deployed flows on mobile Safari and Chrome; neither has been tested in this environment.

## Related

- [Frontend overview](overview.md)
- [Location input](../features/location-input.md)
- [Globe wheel intent decision](../decisions/0001-globe-wheel-intent.md)
- [Globe drawing gesture decision](../decisions/0002-globe-drawing-gesture.md)
- [Position location view decision](../decisions/0003-position-location-view.md)
- [Contextual help placement decision](../decisions/0004-contextual-help-placement.md)
- [CSS organization and phone-first rules](../../frontend/static/css/README.md)
- [Development and testing](../development.md)