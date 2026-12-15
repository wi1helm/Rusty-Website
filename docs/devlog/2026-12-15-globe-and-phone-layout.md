# 2026-12-15 — Globe and phone layout polish

## What changed

Made the workspace navigation and organization-graph toolbar wrap on narrow screens. Globe wheel input now favors page scrolling immediately after a completed drawing and uses a reduced page-scroll delta; drawing closes more forgivingly near its start marker. A follow-up keeps page scrolling active for as long as an area is selected, expands the close radius to 48 CSS pixels, and makes each drawing a continuous gesture: moving toward the start within 45 degrees commits immediately inside the close radius, while releasing early discards the draft. The toolbar keeps Clear but omits Undo and Cancel. See [globe interactions and phone layout](../frontend/globe-interactions.md), [the wheel-intent decision](../decisions/0001-globe-wheel-intent.md), and [the drawing-gesture decision](../decisions/0002-globe-drawing-gesture.md).

## Follow-up — position map editing

Position editors now save the globe center and zoom beside the open-position area, restore that view during edits, and fit older areas without saved camera state. Wheel scrolling now targets the nearest scrollable layer, so a position dialog scrolls internally instead of moving the underlying page; transient search globes remain unchanged. See [the position location view decision](../decisions/0003-position-location-view.md).

## Follow-up — globe zoom and editor help

Wheel zoom no longer anchors to the pointer because MapLibre does not support point-anchored easing with globe projection; it now zooms around the map center. Position drawing instructions moved behind a small help button that straddles the left edge of the map frame and dismisses on another click or Escape. The same compact, component-edge help pattern is recorded in the [frontend overview](../frontend/overview.md).

## Follow-up — shared globe help

The homepage location chooser now uses the same on-demand `?` help as the position editor, replacing its permanent navigation note. Shared styling and dismissal behavior live in `frontend/static/css/components/contextual_help.css` and `frontend/static/js/shared/contextual_help.js`.

## Follow-up — registration and dashboard TODOs

Organization registration derives slugs from names, transliterates common accented characters, and uses one replaceable random-suffix fallback if the generated slug conflicts. User-facing slug editing and dashboard statistics are deferred until those product areas are ready; the dashboard keeps its existing placeholder metrics. Session lifetime is configurable with `SESSION_TTL_SECONDS` and remains 24 hours by default. See the [slug](../decisions/0005-organization-url-slugs.md), [dashboard](../decisions/0006-dashboard-statistics.md), and [session lifetime](../decisions/0007-session-lifetime-configuration.md) decisions.

## Follow-up — mobile map startup

During this pass, the world outline generator's URL pointed at Natural Earth's 10m dataset despite documenting 50m data, producing 435,599 points. It was switched to 50m and regenerated with 58,857 points; a JavaScript test kept that overview geometry below a 100,000-point budget. The homepage error status now wraps on narrow screens, both globe failure messages include a browser/WebGL troubleshooting hint, and the homepage and position editor log MapLibre render errors for diagnosis. The reduced-data version still needed a real phone/browser check and did not prove every mobile failure was resolved. See [globe startup and mobile compatibility](../frontend/globe-interactions.md).

## Follow-up — restore 10m world outline

The generator and checked-in world outline now use Natural Earth 10m again, as requested for the staging check. The generated data contains 435,599 points rather than the 58,857-point 50m output, and the test now guards against accidentally switching back to a coarse dataset. Staging and physical-device behavior remain unverified; see [globe startup and mobile compatibility](../frontend/globe-interactions.md).

## What surprised me

The profile card and dialogs already have flexible widths; the more obvious phone overflow came from the workspace navigation and the graph toolbar.

## Open questions

- Check the layout and scroll feel on simulated and physical phone sizes before treating the chosen spacing and scroll factor as final.