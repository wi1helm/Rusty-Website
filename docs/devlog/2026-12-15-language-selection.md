# 2026-12-15 — English and Swedish interface

## What changed

Added server-resolved English and Swedish UI messages with a separate browser-preference cookie. Askama pages and browser-side form, globe, profile, and API feedback use a shared keyed catalog; API error codes and English fallback fields remain available. The language selector is a round flag button in the top-right corner, switching languages with one click. The local development watcher now monitors templates and server/frontend sources so page changes are rebuilt instead of leaving stale HTML running. See the [localization guide](../frontend/localization.md), [language-selection decision](../decisions/0008-language-selection.md), and [development guide](../development.md).

## What surprised me

The homepage and position editor already share the globe engine, but their search-area and saved-position workflows remain distinct.

## Open questions

- The homepage search data source and expected result behavior remain to be scoped before real search is implemented.