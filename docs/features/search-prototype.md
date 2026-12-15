# The search screen is a prototype, not a search engine

The homepage presents search as a sequence: describe an area, enter a job title or keyword, then inspect a result-like preview. The interesting product idea is that the drawn area can become one part of a future search request. The code today stops before that request exists.

## What happens when someone uses it

[`frontend/static/js/pages/home.js`](../../frontend/static/js/pages/home.js) mounts the shared map engine, enables the keyword stage after an area is drawn, and checks that the keyword field is non-empty. Submitting the form changes the page to its results stage and renders text that explicitly identifies the map and organization profiles as sample content. The handler does not send the drawn area or keywords to the server.

There is no search endpoint in the current API router. The homepage flow is browser-side state and sample content, not a live query with loading, matching, or ranking behavior. The API inventory records this boundary in [the request audit](../backend/api-audit.md#response-and-request-rules).

```mermaid
flowchart LR
    Draw["Draw an area"] --> Continue["Continue to keywords"]
    Continue --> Keywords["Enter a keyword"]
    Keywords --> Preview["Show sample preview"]
    Preview -. "no API request yet" .-> Search["Future search contract"]
```

## Reuse the location input, define search separately

The homepage reuses the map engine because the same geographic-area input is useful here and in the position editor. That reuse is about map behavior; it does not decide which jobs are searchable, how geography matches a job, or how results are ranked. The [location input article](location-input.md) explains the distinction between the shared component and its different callers.

Before replacing the preview with real results, the product and data contract needs answers to questions such as:

- Which job or organization records are in scope, and what source provides them and their geographic data?
- How are records refreshed, and what should happen when location data is missing or stale?
- How do the area and keywords affect matching, filtering, and ordering?
- Which result fields and interactions replace the sample profiles?
- What should the interface show while loading, when there are no matches, and when a request fails?

These are intentionally open discovery questions, not implementation details that can be inferred from the current client-side preview. The underlying [Jobbkartan concept](../product/jobbkartan.md) describes possible geographic models without claiming that one is already implemented.

## Source map

- [`frontend/static/js/pages/home.js`](../../frontend/static/js/pages/home.js) — current page stages and local submit behavior.
- [`frontend/static/js/globe/index.js`](../../frontend/static/js/globe/index.js) — reused location-input engine.
- [`src/api/mod.rs`](../../src/api/mod.rs) — current API route groups; there is no search route.
- [API route inventory](../backend/api-audit.md) — current endpoint list.