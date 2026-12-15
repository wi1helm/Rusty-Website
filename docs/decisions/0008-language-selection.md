# 0008: Resolve language from a browser preference

**Date:** 2026-12-15  
**Status:** accepted

## Context

The app renders HTML with Askama and also creates interactive messages in browser JavaScript. Supporting English and Swedish across both surfaces needs one language choice on the initial server response, without changing account data or causing an English flash while JavaScript starts.

## Decision

Support `en` and `sv` through one keyed catalog. Resolve the locale on the server from a separate `ui_language` cookie, validate its value, and default to English. A round flag button in the top-right corner switches directly between the languages with one click; its same-origin `/language` form sets a one-year preference cookie using the configured cookie security attributes. Give the resolved locale to Askama and provide its matching messages to browser JavaScript.

Keep API error codes and their English fallback message/field values stable. Add explicit message and field localization keys so browser forms select translated text by identifier rather than by matching English prose. Do not persist the preference in a user account or translate user-entered content.

## Alternatives considered

- Client-only translation: avoids threading the locale through server-rendered route contexts, but the initial HTML stays English and can briefly disagree with the browser preference.
- Account setting: follows a person across devices, but couples this UI preference to account persistence and is outside this feature's scope.
- Reuse the login session cookie: mixes a non-authentication preference with session lifecycle and security semantics.

## Consequences

Pages render a correct `lang` and selected language on the first response, and the same catalog serves templates, dynamic messages, and API/form errors. The app carries an additional browser cookie and embeds the selected catalog for browser code. Adding a language requires catalog entries and locale parsing; account-level synchronization and user-entered content translation remain out of scope.