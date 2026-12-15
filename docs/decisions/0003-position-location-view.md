# 0003: Persist the position location map view

**Date:** 2026-12-15  
**Status:** accepted

## Context

Position editors store an open-position area, but previously reopened it using the globe's default camera. The same globe component is also used for transient search drawing, which should not acquire position-specific persistence.

## Decision

Store the globe center and zoom as `locationView` beside `location` in the open-position status information. Capture the view when the position form is saved and restore it when editing that position. Validate the persisted center and zoom at the API boundary. Do not persist camera state for search globes; fit legacy saved areas that do not yet have a view.

## Alternatives considered

- Store view state with the polygon geometry: would mix presentation state into the GeoJSON shape.
- Store camera state in a separate database column: requires a schema change for state already stored in status JSON.
- Persist every globe's view: would give transient search views persistence they do not need.

## Consequences

Position view state travels with the position's open-status location and remains subject to the existing status-information size limit. Camera state currently covers center and zoom; globe rotation and pitch are disabled by the map configuration. Legacy areas receive a fitted view on load.