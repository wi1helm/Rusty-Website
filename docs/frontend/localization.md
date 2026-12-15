# English and Swedish interface

## Supported languages and preference

The interface supports English (`en`) and Swedish (`sv`). The server reads the `ui_language` browser-preference cookie for each page request; an absent or unsupported value resolves to English. A round flag button fixed at the top-right of every page switches directly to the other language with one click. It submits a same-origin `POST` to `/language`, which validates the selected code, sets the preference cookie, and returns to the same-origin referring page when available (otherwise `/`). The cookie is separate from the login `session` cookie and is not tied to an account.

The preference cookie lasts one year and follows the configured cookie `Secure`, `HttpOnly`, and `SameSite` settings. It is scoped to `/`. English remains the fallback for an unknown message key or a missing Swedish translation.

## Rendering and browser messages

[`frontend/locales/interface.json`](../../frontend/locales/interface.json) is the keyed English/Swedish interface catalog. Rust loads it through `src/localization.rs` for server-rendered templates, and [`frontend/templates/base.html`](../../frontend/templates/base.html) renders the resolved locale as the HTML `lang` and supplies the locale and catalog to browser code in the body data attributes. Route template contexts receive the same resolved locale, so the selected language is present in the initial response rather than applied after page load.

Browser modules use [`frontend/static/js/shared/locale.js`](../../frontend/static/js/shared/locale.js) to resolve catalog keys and interpolate values. Unknown browser-side keys use the supplied English fallback. User-entered organization names, profile descriptions, position titles, and other saved content are not translated.

## API and form errors

API responses keep their existing stable `code`, English `message`, and optional English `fields`. They also include a `messageKey` and, for field errors, a `fieldKeys` map from field name to catalog key. [`frontend/static/js/api.js`](../../frontend/static/js/api.js) uses those keys to display the selected language; it does not infer a translation by matching English prose. Existing clients can continue using the English fallback fields.

The preference is browser-local; it does not follow a signed-in account across devices. Adding languages or changing the preference scope requires updating the catalog and locale resolver. The homepage search remains a local sample preview; search data and behavior are not part of localization. See the [frontend overview](overview.md) for the open search-discovery questions.

## Verification

`npm test` checks catalog parity, template and browser translation-key references, localized API/form errors, and the Rust route and cookie behavior.