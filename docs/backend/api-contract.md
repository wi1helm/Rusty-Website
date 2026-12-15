# The API contract between browser and server

The API is the boundary where interactive browser behavior becomes a server-side operation. The browser can guide a person through a form, but the server decides whether the submitted data is valid, whether the user is allowed to change it, and whether the change is persisted.

## One response shape for ordinary API calls

Successful API responses use an `ok` flag and a `data` value. Errors use the same outer flag and put stable machine-readable codes and display information in `error`:

```json
{"ok":true,"data":{}}
```

```json
{"ok":false,"error":{"code":"VALIDATION","message":"Enter a valid email address and password.","messageKey":"validation.login.credentials","fields":{"email":"Enter a valid email address."},"fieldKeys":{"email":"validation.email"}}}
```

The HTTP status remains meaningful, while `code` gives browser code a stable category. Human-readable `message` and `fields` remain useful fallback values; localization uses `messageKey` and `fieldKeys`, not matching English prose. The browser helper in [`frontend/static/js/api.js`](../../frontend/static/js/api.js) translates those keys and returns a consistent result to page modules.

## JSON for mutations, multipart for binary files

Mutating `/api` requests use `application/json`, checked by middleware in [`src/api/mod.rs`](../../src/api/mod.rs). The browser sends same-origin credentials through `postJson()` in [`frontend/static/js/api.js`](../../frontend/static/js/api.js). Profile-image upload is the deliberate exception: it uses `multipart/form-data` so the request can carry an image file and its `image_type` field without converting the binary data into JSON. The browser leaves the multipart boundary header to `fetch()`.

The image route does not use a looser validation path; it has its own streaming size limit, format and dimension checks, and normalization pipeline. See [From image upload to stored profile image](../features/profile-images.md).

## Validation and authorization stay server-side

Page JavaScript can check for obvious mistakes and show field feedback, but API handlers validate request data again and check the current user's role before changing protected resources. A well-formed JSON body is not evidence that its contents are safe or permitted. The shared error helpers in [`src/api/error.rs`](../../src/api/error.rs) keep the response format consistent for handler errors and framework rejections.

The organization profile editor sends profile fields, positions, and connections in one request. The server validates graph relationships and location data before asking the repository to save the profile and graph together. See [How the organization profile graph works](../features/profile-graph.md).

## Where to look next

- [API route inventory](api-audit.md) — endpoint methods, inputs, success results, errors, and current callers.
- [`src/api/response.rs`](../../src/api/response.rs) — success envelope.
- [`src/api/error.rs`](../../src/api/error.rs) — error codes, localization keys, and normalization.
- [`src/api/mod.rs`](../../src/api/mod.rs) — API router and mutation content-type policy.
- [`frontend/static/js/api.js`](../../frontend/static/js/api.js) — browser JSON and multipart request helpers.