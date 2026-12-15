# Why the Canvas globe can still feel slow

Removing WebGL removes a graphics-context dependency; it does not make map rendering free. The Canvas globe still has to project geographic coordinates, clip spherical shapes to the visible side of Earth, convert those shapes to Canvas paths, and paint them. Most of that preparation runs in JavaScript on the browser's main thread, so a large frame can delay pointer feedback and page interaction.

## The main costs

### Every view change requires new projected paths

`d3-geo` calculates paths for the current orthographic projection. Rotation changes the projection, so screen-space paths cannot simply be reused from the previous frame. The renderer uses spherical-cap bounds to skip fully hidden rings and draws reduced display geometry during movement, but visible coastline and landscape rings still need projection and clipping. Canvas avoids WebGL initialization; it does not avoid this CPU work.

### Exact geographic data is sizeable

The checked-in Natural Earth 10m world outline has 435,599 source points. The 25 Swedish landscape boundaries contain another 136,220 points. Exact landscape coordinates remain available for click containment, drawing, and saving; they are not discarded to make rendering faster.

The generated JavaScript source sizes show the effect of the display-only levels of detail (LOD):

| Data | Points | Generated source bytes |
| --- | ---: | ---: |
| Full world outline | 435,599 | 10,715,285 |
| World display LOD | 60,354 | 1,383,808 |
| Exact landscape data | 136,220 | 3,773,394 |
| Landscape display LOD | 8,959 | 217,170 |

These are raw checked-in JavaScript file sizes, before HTTP compression and before JavaScript runtime objects use memory. The initial renderer imports the world LOD and both exact and display landscape data (about 5,374,372 source bytes in total); the full world files are deferred until zoom 7 or closer while the globe is idle. Thus ordinary movement avoids parsing the full world outline, while the exact landscapes remain available for selection and persistence.

The renderer uses display-only simplified outlines: 0.06 degrees for the world and 0.002 degrees for the landscape LOD. The simplifier retains source vertices and unwraps longitude around the antimeridian, but omitted vertices mean the rendered boundary is an approximation between retained points; the angular tolerance is not a geodesic error guarantee. It also checks each simplified ring’s spherical winding against its source and keeps the original ring if simplification changes that winding. This avoids turning a polar land outline into its complementary ocean area; the world LOD consequently contains 60,354 rather than 43,883 points. These reduced paths are for drawing only: click testing and saved geometry use the exact source landscape polygons, and the full world outline is selected for drawing at close idle zoom. A saved Polygon or MultiPolygon is never simplified or rounded to fit storage.

## A repeatable local measurement

Run the diagnostic from the repository root:

```sh
node scripts/earth/benchmark-globe-render.mjs
```

On the current Node v26.13.1 environment, a 400-by-400 mock Canvas run measured 108.68 ms for the first path-building frame, 12.44 ms for the median steady frame, and 23.91 ms at the 95th percentile. A 60 Hz frame budget is about 16.7 ms, so the JavaScript path work alone can exceed that budget in this diagnostic. The first frame also prepares feature geometries and spherical bounds; timings vary between runs.

This is a repeatable CPU-path diagnostic, not a browser benchmark. Its mock context does not rasterize pixels and it does not measure network transfer, browser Canvas behavior, device memory, or mobile performance. The measurements do not prove the cause of the lag on a particular phone; browser profiling is still required.

## What remains to measure

- Record frame time and long tasks in the affected browser while rotating, zooming, selecting a landscape, and drawing; distinguish JavaScript path work from Canvas painting.
- Repeat at the actual viewport sizes and device-pixel ratios on desktop and mobile Safari/Chrome, then compare with the local diagnostic rather than treating Node timings as device results.
- Measure startup transfer, parse time, and memory separately. Raw source bytes are not compressed transfer size or decoded memory use.
- If browser profiles show path construction dominates, consider another display LOD or moving geometry preparation off the main thread. If painting dominates, test pixel ratio and Canvas layer strategies. Any optimization must leave source coordinates and saved GeoJSON untouched.

The profile editor and homepage share the same renderer but have separate workflows; a performance fix should preserve both. The current lack of a non-map fallback is tracked in [Location input](location-input.md#when-the-globe-cannot-start), and mobile/staging verification remains open in [Work items](../work-items.md).