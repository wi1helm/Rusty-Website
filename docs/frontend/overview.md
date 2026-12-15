# Frontend overview

The browser UI is a combination of server-rendered Askama HTML, CSS, and vanilla JavaScript modules. The server supplies the initial page and owns authorization, validation, and durable changes; browser modules add interactions and send requests when a user changes data.

## From page markup to interaction

The browser-facing files are grouped under `frontend/`: `frontend/templates/` defines page structure, and `frontend/static/` contains CSS, JavaScript, and other served assets. Page entry modules under `frontend/static/js/pages/` initialize page-specific behavior, while `frontend/static/js/shared/`, `frontend/static/js/globe/`, and `frontend/static/js/profile/` contain behavior reused across pages. The keyed language catalog is `frontend/locales/interface.json`; Rust resolves it through `src/localization.rs`.

```mermaid
flowchart LR
    Template["Askama template"] --> Browser["Browser page"]
    Assets["CSS and page modules in frontend/static/"] --> Browser
    Browser --> PageJS["Page JavaScript"]
    PageJS --> Client["frontend/static/js/api.js"]
    Client -->|"fetch()"| API["Rust /api route"]
    API -->|"JSON response envelope"| Client
```

Feature details live in focused articles: [location input](../features/location-input.md), the [search prototype](../features/search-prototype.md), and the [organization profile graph](../features/profile-graph.md). The homepage’s search-shaped flow is a local sample preview, not a request to a search API.

The shared location chooser uses a native Canvas 2D orthographic globe backed by the existing geographic data and `d3-geo`; its projection, clipping, drawing, regional selection, and zoom-level behavior are described in [map input interactions](globe-interactions.md).

The browser API helpers live in [`frontend/static/js/api.js`](../../frontend/static/js/api.js). JSON requests and multipart image uploads share response parsing; upload-specific validation and storage are described in [the profile image pipeline](../features/profile-images.md). English and Swedish are resolved on the server and supplied to browser modules; see the [localization guide](localization.md).

Optional interface help uses shared styling and click/Escape dismissal behavior in [`frontend/static/css/components/contextual_help.css`](../../frontend/static/css/components/contextual_help.css) and [`frontend/static/js/shared/contextual_help.js`](../../frontend/static/js/shared/contextual_help.js). The placement rationale is in the [contextual help decision](../decisions/0004-contextual-help-placement.md).

## Related architecture

- [Backend overview](../backend/overview.md)
- [Map input interactions](globe-interactions.md)
- [API contract](../backend/api-contract.md)
- [Glossary](../glossary.md)