# 0002: Globe drawing gesture

**Date:** 2026-12-15  
**Status:** accepted

## Context

An unfinished trace remained visible after the pointer was released, allowing one area to be drawn across multiple presses. Closing also depended on releasing near the start marker, making the final step less immediate.

## Decision

Treat an area as one continuous primary-pointer gesture. Releasing, canceling, or losing pointer capture before the shape is closed discards the draft. Automatically commit a valid shape when the pointer moves within 48 CSS pixels of its starting point while traveling within 45 degrees of the vector toward the start, without requiring release or double-click.

## Alternatives considered

- Keep unfinished traces across releases: this makes accidental interruptions indistinguishable from deliberate multi-stroke drawing.
- Close only on release: this requires an extra action after returning to the start.
- Keep the smaller close target: a larger target is more forgiving when pointer movement is imprecise.

## Consequences

Drawing is limited to one press-and-move gesture, and users can finish by moving toward the start. Releasing early loses the draft; the direction check avoids closing while the user is still moving away, while the 48-pixel radius and 45-degree threshold should be checked on mouse, trackpad, and touch hardware.