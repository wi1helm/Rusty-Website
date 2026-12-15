# Architecture decisions

Decision records explain why a technical choice was made. They complement feature articles, which describe how the current behavior works.

- [Globe wheel intent](0001-globe-wheel-intent.md) — distinguish zoom from page scrolling over the map.
- [Globe drawing gesture](0002-globe-drawing-gesture.md) — draw in one continuous press and close near the start.
- [Position location view](0003-position-location-view.md) — save and restore the map view for a position location.
- [Contextual help placement](0004-contextual-help-placement.md) — place help controls on component edges away from busy content.
- [Organization URL slugs](0005-organization-url-slugs.md) — normalize generated organization URLs and handle one collision fallback.
- [Dashboard content](0006-dashboard-statistics.md) — defer replacing placeholder metrics until the product direction is ready.
- [Session lifetime configuration](0007-session-lifetime-configuration.md) — configure server-side session expiry while retaining the 24-hour default.
- [Language selection](0008-language-selection.md) — resolve English or Swedish from a browser preference.
- [World outline resolution](0009-world-outline-resolution.md) — use Natural Earth 10m data for staging validation.
- [Canvas 2D spherical globe](0010-canvas-spherical-globe.md) — replace the WebGL renderer while preserving geographic coordinates and existing location workflows.

Use the [ADR template](0000-template.md) when recording a new decision. If an accepted decision changes, add a new record that supersedes it rather than rewriting the historical rationale.