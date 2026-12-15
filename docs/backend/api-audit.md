# API route inventory and request audit

This reflects the current Rust/Axum API and Askama frontend after the JSON migration. Mutating API requests use JSON except for the image upload; API successes and failures share one response envelope. The browser forms remain semantic forms, but their submit handlers prevent navigation and send requests through `frontend/static/js/api.js`.

## Request and endpoint inventory

| Endpoint | Method | Request format / data | Success response | Error response | Frontend caller |
|---|---|---|---|---|---|
| `/api/auth/login` | POST | JSON: `email`, `password` | `200`, `{ "ok": true, "data": { "redirectTo": "/dashboard" } }` plus session cookie | Shared error envelope; validation errors identify `email` or `password` | `frontend/templates/auth/login.html`, `frontend/static/js/pages/login.js` |
| `/api/auth/logout` | POST | JSON: `{}` | `200`, data contains `redirectTo: "/login"`; expires the session cookie | Shared error envelope | `frontend/templates/workspace/base.html`, `frontend/static/js/pages/workspace.js` |
| `/api/organizations/registration` | POST | JSON: `name`, `email`, `password`, `confirm` | `201`, data contains `redirectTo: "/dashboard"` plus session cookie | Shared error envelope; validation errors identify the affected field | `frontend/templates/organizations/registration.html`, `frontend/static/js/pages/registration.js` |
| `/api/join` | POST | JSON: `email`, `code`, `password`, `confirm_password` | `200`, data contains `redirectTo: "/dashboard"` plus session cookie | Shared error envelope; validation errors identify `code`, `password`, or `confirm_password` | `frontend/templates/organizations/join.html`, `frontend/static/js/pages/join.js` |
| `/api/members/invitations` | POST | JSON: `email` | `200`, `{ "ok": true, "data": {} }` | Shared error envelope; email validation identifies `email` | Invitation form in `frontend/templates/workspace/members.html`, `frontend/static/js/pages/members.js` |
| `/api/members/{member_id}/role` | POST | JSON: `role` | `200`, `{ "ok": true, "data": {} }` | Shared error envelope; invalid roles identify `role` | Role form in `frontend/templates/workspace/members.html`, `frontend/static/js/pages/members.js` |
| `/api/members/{member_id}/remove` | POST | JSON: `{}` | `200`, `{ "ok": true, "data": {} }` | Shared error envelope | Remove form in `frontend/templates/workspace/members.html`, `frontend/static/js/pages/members.js` |
| `/api/members/invitations/{invitation_id}/revoke` | POST | JSON: `{}` | `200`, `{ "ok": true, "data": {} }` | Shared error envelope | Revoke form in `frontend/templates/workspace/members.html`, `frontend/static/js/pages/members.js` |
| `/api/profile/update` | POST | JSON: `display_name`, `about`, `links`; current frontend also sends `positions` and `connections` | `200`, `{ "ok": true, "data": {} }`; profile and graph are saved atomically when both graph fields are provided | Shared error envelope; validation errors identify `display_name`, `about`, `links`, or `positions` | Save button in `frontend/templates/workspace/profile.html`, `frontend/static/js/profile/save.js` |
| `/api/profile/update-graph` | POST | JSON: `positions`, `connections` | `200`, `{ "ok": true, "data": {} }` | Shared error envelope; validation errors identify `positions` | Legacy API compatibility route; no current frontend caller |
| `/api/profile/image` | POST | `multipart/form-data`: `image_type`, binary `image` file | `200`, `{ "ok": true, "data": {} }` | Shared error envelope; upload errors are shown in the image dialog | Upload dialog in `frontend/templates/workspace/profile.html`, `frontend/static/js/profile/image_upload.js` |
| `/`, `/login`, `/registration`, `/organization`, `/join`, `/dashboard`, `/members`, `/settings`, `/profile`, `/{slug}` | GET | No request body; query/path values as applicable | Server-rendered HTML; public profile slug may redirect to its canonical slug | HTML error or not-found page | Browser navigation and links in templates |
| `/images/{*key}` | GET | Image key in path | `200 image/webp` bytes with cache headers | `404` or `500` HTTP status | `<img>` resources from profile templates |
| `/assets/*`, `/favicon.ico` | GET | Static path; no body | Static CSS/JS/image bytes | Static-serving HTTP error | Stylesheets, scripts, favicon, and ES module imports |

## Response and request rules

- Every API success is `{ "ok": true, "data": { ... } }`; empty results use `data: {}`. Every API error is `{ "ok": false, "error": { "code", "message", "fields?" } }`.
- Error codes are `VALIDATION`, `UNAUTHORIZED`, `FORBIDDEN`, `NOT_FOUND`, `CONFLICT`, `RATE_LIMITED`, `PAYLOAD_TOO_LARGE`, and `SERVER`. HTTP statuses remain meaningful; error codes are not generated from the status number.
- Mutating `/api` routes require `Content-Type: application/json`, except `/api/profile/image`, which stays multipart so the browser can set its boundary.
- `frontend/static/js/api.js` owns application `fetch()` calls. `postJson()` sends JSON and always returns `{ok, data}` or `{ok: false, error}`; network failures return code `NETWORK`. `postMultipart()` uses the same response parser without setting the multipart content type.
- Login, registration, join, logout, and member-management forms call `preventDefault()`, read their values with `FormData`, disable submit buttons while pending, and display field or general errors without `alert()`.
- Profile saves use one request for profile and graph data. A failed save does not reload the page or reset the map/editor state. Successful image upload updates the visible image locally rather than reloading.
- The homepage keyword form only displays a local sample preview; it does not call a search API. No application-owned `XMLHttpRequest`, `sendBeacon`, `EventSource`, or WebSocket usage is present.

## Validation and compatibility notes

- Validation is performed by the backend. Field-level messages are returned when an input can be identified; authorization, conflict, unavailable-service, and unexpected server errors use general messages.
- Profile validation covers display name, about length, links, graph positions/connections, statuses, and geometry. Image validation covers required fields, file type and size, decoded format, dimensions, and pixel limits. Membership and invitation operations enforce role and organization rules server-side.
- The older HTML POST routes for `/join` and `/members/...` remain mounted for compatibility, but no current template form targets them. They are separate from the JSON `/api` calls above.
- Session cookie settings remain unchanged: `HttpOnly`, `SameSite=Lax`, and `Secure` outside development.