# Globe interactions and phone layout
> Status: partly built

## In plain words

The globe should not steal a page-scroll gesture and turn it into zoom just because the pointer happens to be over the map. Drawing an area should also give a clear, forgiving target for closing the shape. Position editors should reopen their saved location at the same map view used when that location was saved.

## How it works

`static/js/globe/index.js` mounts the map and its interaction controller in `static/js/globe/globe.js`. The controller zooms only when the pointer is over the globe surface, no area is selected, and no recent page scroll or drawing has indicated another intent. Globe wheel zoom changes the zoom level around the map center because MapLibre does not support point-anchored easing under globe projection. Wheel scrolling uses half of the converted delta and targets the nearest scrollable ancestor (such as the position editor dialog); when none exists, it scrolls the page. Ctrl/Cmd-wheel remains browser-controlled; Shift-wheel preserves horizontal scrolling. The conversion and cooldown are covered by `static/js/globe/globe.test.js` and `static/js/globe/wheel_zoom.test.js`.

```mermaid
flowchart TD
    Wheel[Wheel input over globe] --> BrowserZoom{Ctrl or Cmd held?}
    BrowserZoom -->|Yes| Browser[Browser handles zoom]
    BrowserZoom -->|No| Intent{Area selected, recent scroll, or outside surface?}
    Intent -->|Yes| Page[Scroll nearest layer at half delta]
    Intent -->|No| Globe[Zoom globe]
```

In draw mode, each area is one continuous primary-pointer gesture. Releasing, canceling, or losing pointer capture before closure discards the whole draft. A valid area closes automatically within 48 CSS pixels of its starting point only when the pointer is moving back toward it (within 45 degrees); no release or double-click is needed to finish it. While an area remains selected, unmodified wheel input scrolls its nearest scrollable ancestor rather than zooming the globe. Position editors save the map center and zoom alongside the open-position polygon and restore that view when editing; older polygons without a saved view are fitted to the map. Search globes do not persist a view. Position drawing guidance and homepage location-chooser guidance use the shared `?` control straddling the left edge of the map frame; another click or Escape dismisses the message. The toolbar keeps Clear available when there is a draft or selected area, and omits the Undo and Cancel buttons.

Phone styles are the default. The workspace navigation wraps instead of forcing one long row, and the graph toolbar wraps within its container with extra top clearance for narrow layouts. Wider graph sizing remains in `static/css/components/graph.css`; workspace navigation is in `static/css/pages/workspace.css`.

## Open questions

- Check the 50% page-scroll factor, 48-pixel close radius, and 45-degree closure direction on a mouse, trackpad, and touch device; adjust only if real use shows any of them is too strong or too forgiving.
- Manually verify the profile page and graph at narrow phone widths, including 320px, because CSS unit tests do not detect visual clipping.

## Related

- [Frontend overview](overview.md)
- [Globe wheel intent decision](../decisions/0001-globe-wheel-intent.md)
- [Globe drawing gesture decision](../decisions/0002-globe-drawing-gesture.md)
- [Position location view decision](../decisions/0003-position-location-view.md)
- [Contextual help placement decision](../decisions/0004-contextual-help-placement.md)
- [CSS organization and phone-first rules](../../static/css/README.md)
- [Development and testing](../development.md)