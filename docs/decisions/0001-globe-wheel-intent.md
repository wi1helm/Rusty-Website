# 0001: Separate globe zoom from page-scroll intent

**Date:** 2026-12-15  
**Status:** accepted

## Context

When a user scrolls the page near the globe, the pointer can move over the map and make the same wheel gesture zoom instead. This is especially surprising after drawing an area, when scrolling usually means the user is moving on. The globe should remain zoomable before an area is selected.

## Decision

Zoom only when the pointer is on the globe surface, no area is selected, and there has been no page scroll or successful area drawing during the 500 ms intent cooldown. Globe wheel zoom changes the zoom level around the map center because MapLibre does not support point-anchored easing under globe projection. When wheel input should scroll, target the nearest scrollable ancestor using half the converted wheel delta; fall back to the page when no such ancestor exists. This lets a globe inside a modal editor scroll that editor rather than the underlying page. Ctrl/Cmd-wheel remains under browser control, and Shift-wheel keeps its horizontal-scroll behavior.

## Alternatives considered

- Let all wheel input scroll at full speed: does not meet the preference for gentler scrolling over the map.
- Continue zooming while an area remains selected: scrolling after completing a shape is more likely to mean moving down the page than zooming out.
- Disable wheel zoom entirely: would remove a useful map navigation interaction.

## Consequences

The containing scroll layer moves more slowly while the pointer is over the globe, and wheel zoom remains available before an area is selected or after it is cleared and the cooldown has expired. The 50% factor and cooldown should be reviewed on real mouse and trackpad hardware.