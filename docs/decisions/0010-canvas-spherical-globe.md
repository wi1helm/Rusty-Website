# 0010: Canvas 2D spherical globe

**Date:** 2026-12-15  
**Status:** accepted

## Context

Both homepage and position editing used the shared MapLibre renderer, which requires WebGL. The location interaction is an area drawn on Earth, so a rendering failure blocks input rather than merely removing a visual aid. The existing checked-in data contains a Natural Earth global land outline and 25 Swedish landscape polygons; it does not contain political country boundaries. The profile API previously accepted only a single-ring Polygon with 256 vertices and a 10-KB status limit, while the largest existing landscape is an exact, multipart boundary of 16,680 vertices and about 361 KB as GeoJSON.

## Decision

- Render the shared globe with the browser’s native Canvas 2D API and an orthographic spherical projection using the already-declared `d3-geo` package for clipping, path generation, inverse projection, containment, and geodesic metrics.
- Preserve existing geographic source points. Pointer positions are inverse-projected into longitude/latitude before drawing; rotation and zoom change the view, not saved geometry.
- Keep existing Polygon records compatible and allow exact MultiPolygon geometry for landscape selection. Bound locations at 20,000 total vertices and 128 polygons, status JSON at 512 KiB, and the graph-update body at 16 MiB. Do not silently simplify or round geometry to make it fit.
- Use only the existing land and landscape assets. Do not present the land outline as national borders or add a new political-boundary dataset as part of this change.
- Keep the homepage and position-editor workflows distinct while sharing one renderer. Use zoom thresholds and spherical-cap filtering to avoid drawing unrelated detail.
- Generate render-only LOD data from existing source vertices: 60,354 world points from the 435,599-point source and 8,959 landscape points from the 136,220-point source. Use the reduced paths during interaction; defer full world and landscape display geometry to idle zoom 7 and above. Preserve each ring’s spherical winding, falling back to its original source points when simplification would change the winding. Exact source landscape coordinates remain available for hit testing and persistence.

## Alternatives considered

- Keep MapLibre: it retains the existing renderer but keeps the WebGL initialization requirement that motivated this change.
- Use a flat equirectangular or SVG map: it avoids WebGL but does not preserve the requested interactive 3D globe.
- Implement projection and spherical clipping from scratch: it avoids a renderer library but duplicates mature clipping and inverse-projection math already available in `d3-geo`.
- Add political country boundaries: this would require a new geographic source; the owner chose to use current data only.

## Consequences

The interface retains the globe and area-drawing concept without requiring WebGL. Existing Polygon data remains readable; selected landscapes are stored as exact GeoJSON MultiPolygons and can use substantially more bandwidth and storage than drawn areas. Display LOD reduces the work for ordinary frames but Canvas still projects and clips visible paths on the CPU. A local mock-context benchmark is not device evidence; browser profiling, mobile performance, staging, and physical-device behavior still require verification. There is still no non-map fallback if Canvas or geographic data cannot initialize.