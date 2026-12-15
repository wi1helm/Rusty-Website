# 0004: Place contextual help on component frame edges

**Date:** 2026-12-15  
**Status:** accepted

## Context

Optional help should be easy to find without taking space from the component's working surface. On the position globe, the help control inside the map competed with map controls and could clutter the side used for scrolling.

## Decision

Place a small blue circular `?` control so it straddles the relevant component's frame rather than sitting inside its content. Prefer the left edge when the right side is busy. Open a short contextual message on demand and dismiss it when the user clicks elsewhere or presses Escape.

## Alternatives considered

- Place the control inside the component: consumes working space and can overlap component controls.
- Prefer the right edge: can add clutter beside scrollbars or existing controls.

## Consequences

Components with clipped content may need a separate outer frame so the control can straddle the edge without being clipped. Reuse the shared `contextual_help.css` and `contextual_help.js` assets for consistent styling and dismissal behavior. The placement should be checked at narrow widths to avoid covering adjacent content.