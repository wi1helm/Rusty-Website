# 0005: Generate organization URLs and isolate collision fallback

**Date:** 2026-12-15  
**Status:** accepted

## Context

Organization URLs are derived from organization names. Basic character replacement produced awkward URLs for accented names, and a duplicate generated slug caused registration to fail. User-facing slug changes can be handled later through organization settings; registration should not add slug-editing UI ahead of that work.

## Decision

Normalize generated slugs to lowercase ASCII, collapse non-alphanumeric runs into one hyphen, discard leading and trailing hyphens, and transliterate common accented Latin letters. Keep slugs to 63 characters. If the generated slug conflicts with an existing organization, call a separate fallback helper once; the current helper appends a short random identifier while preserving a readable part of the name. Keep the helper independent so the fallback strategy can change without rewriting registration flow.

If the fallback also conflicts, return the conflict rather than looping through generated variants. Continue rejecting slugs that match reserved application routes.

## Alternatives considered

- Reject every duplicate: simple, but creates needless registration failures for organizations with common names.
- Preserve arbitrary Unicode in URLs: offers fewer normalization surprises but complicates routing and URL interoperability.
- Retry a numeric sequence of suffixes: adds an arbitrary retry limit and couples collision handling to one strategy.

## Consequences

Organization slugs are generated from names during registration; editing them is not yet exposed. Common Latin diacritics remain recognizable after transliteration; people using other scripts may receive a shorter transliterated name. A collision and a fallback collision can still return a conflict.