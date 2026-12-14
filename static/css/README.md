# CSS organization

Styles are grouped by responsibility, not by device:

- `base.css` defines shared design tokens, resets, and site-wide defaults.
- `components/` contains styles reused by more than one page or feature.
- `pages/` contains styles owned by one page or page family.

## Responsive layout

Write the default rule for a narrow phone first. Add `@media (min-width: ...)`
rules only when the content needs more room or a different layout; choose the
breakpoint where that change becomes useful, rather than targeting a named
device. Keep those wider-layout rules in the stylesheet that owns the component
or page. Do not create mobile-, tablet-, or desktop-only stylesheets.

Prefer fluid layout tools such as Grid, Flexbox, `min()`, and `clamp()` when
they avoid unnecessary breakpoint overrides. When editing responsive styles,
remove obsolete overrides instead of adding another rule that competes in the
cascade.

## Shared styles

Add reusable color values and other site-wide design tokens to `:root` in
`base.css`. Keep selectors scoped to their page or component, and avoid
duplicating a component's base styles across page stylesheets.