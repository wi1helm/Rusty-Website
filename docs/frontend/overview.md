# Frontend overview
> Status: partly built

## In plain words

The frontend is what runs in the browser: HTML rendered from templates, CSS, and vanilla JavaScript modules. JavaScript handles interactive forms and page behavior; the backend still owns validation and durable data changes.

## How it works

Askama templates under `templates/` provide page markup. Browser assets are under `static/`. Page entry modules live in `static/js/pages/`; reusable behavior is grouped in `static/js/shared/`, `static/js/globe/`, and `static/js/profile/`. The page-specific modules call `static/js/api.js` for JSON requests; profile-image uploads use multipart data but share its response handling. CSS is grouped into base styles, reusable components, and page styles under `static/css/`; `static/css/components/contextual_help.css` provides the shared frame-edge help treatment.

```mermaid
flowchart LR
    Template["Askama template"] --> Browser["Browser page"]
    Assets["CSS and page modules in static/"] --> Browser
    Browser --> PageJS["Page JavaScript"]
    PageJS --> Client["static/js/api.js"]
    Client -->|"fetch()"| API["Rust /api route"]
    API -->|"JSON response envelope"| Client
```

The home keyword form currently displays a local sample preview; it does not call a search API. Browser navigation, static assets, and image resources are ordinary browser requests rather than application API calls.

### Contextual help

Keep optional interface guidance compact: use a small blue circular `?` button straddling the relevant component's frame edge, preferably on the left when the right side is busy. `static/css/components/contextual_help.css` and `static/js/shared/contextual_help.js` provide the shared styling and click/Escape dismissal behavior. Show a short message on demand instead of keeping long instructions permanently over the main interface. See the [contextual help placement decision](../decisions/0004-contextual-help-placement.md).

## Open questions

- TODO: Add focused pages for the profile editor, authentication forms, and member management.
- TODO: Record the frontend module and CSS folder conventions once their responsibilities have dedicated topic pages.

## Related

- [Backend overview](../backend/overview.md)
- [Globe interactions and phone layout](globe-interactions.md)
- [Glossary](../glossary.md)
- [API audit](../backend/api-audit.md)
- [Security and architecture review](../security/audit-report.md)