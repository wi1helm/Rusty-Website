# Glossary
> Status: partly built

## In plain words

This page gives short, beginner-friendly meanings for words used across the project. It is intentionally small; add a term when it helps explain a real part of the application.

## How it works

| Term | Meaning in this project |
| --- | --- |
| API | A route that lets the browser send data to the server and receive a result. Most state-changing API requests use JSON; profile-image upload uses multipart data. |
| Response envelope | The consistent outer shape around an API result: success has `ok` and `data`; failure has `ok: false` and an `error` object. |
| Session | The server-side record that keeps a browser signed in. The browser has a session cookie that identifies it. |
| Slug | A readable identifier used in a public organization-profile URL. |
| Migration | A versioned database change that the application applies to PostgreSQL. |
| Repository | A storage-facing interface used by application code so services do not need to depend directly on a particular database implementation. |
| CSRF | Cross-site request forgery: an unwanted state-changing request initiated from another site. The application has middleware that checks these requests. |
| Multipart form data | A request format that can carry both regular fields and binary files, used for profile-image uploads. |

## Open questions

- TODO: Add domain terms for members, organizations, invitations, and profile graphs as their docs pages are written.

## Related

- [Backend overview](backend/overview.md)
- [Frontend overview](frontend/overview.md)
- [API audit](backend/api-audit.md)