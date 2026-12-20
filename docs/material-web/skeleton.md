# HTML Skeleton

Status: planned, not implemented. Design of Surface, not a specification of
Google (**to confirm** that MD3 has no skeleton). Coverage: foundations only.
Read the [shared design](../material-web.md) and the
[plan](../component-expansion.md) first.

A skeleton keeps the place and the rough shape of content that loads.

## Types and builder

- `skeleton<H: Host>(options: SkeletonOptions<'_>) -> Option<Node<H>>`
- `skeleton_group<H: Host>(options: SkeletonGroupOptions<'_, H>) -> Option<Node<H>>`
- No custom element.
- `SkeletonShape`: `Text` (default), `Block`, `Circle(AvatarSize)`

| `SkeletonOptions` | Default | Notes |
| --- | --- | --- |
| `shape` | `Text` | |
| `lines` | `1` | Only `Text`. 1 to 10 |
| `data_attrs` | `[]` | Validated `data-*` attributes |

| `SkeletonGroupOptions` | Default | Notes |
| --- | --- | --- |
| `label` | Required | Name of the busy region, from the app, for example "Loading orders" |
| `children` | `[]` | `H::Slot`. Skeletons and the app's layout. At least one |
| `data_attrs` | `[]` | Validated `data-*` attributes |

`skeleton` returns `None` for `lines` outside 1 to 10, `lines` other than 1 with
a shape other than `Text`, or invalid `data-*` attributes. `skeleton_group`
returns `None` for a blank `label`, no child, or invalid `data-*` attributes.

There is no width or height option, because a component writes no `style`
attribute. The app sizes the parent with its own class. A `Block` fills the
parent and is at least 48 high (a design of Surface).

This differs from [issue 440](https://github.com/chrischeng-c4/surface/issues/440),
which asks for a width and a height: there is no such option, because a
component writes no `style` attribute.

## HTML structure

```html
<div class="sm-skeleton-group" role="group" aria-busy="true" aria-label="Loading orders">
  <span class="sm-skeleton sm-skeleton--circle sm-skeleton--medium" aria-hidden="true"></span>
  <span class="sm-skeleton sm-skeleton--text" aria-hidden="true">
    <span class="sm-skeleton__line"></span>
    <span class="sm-skeleton__line"></span>
  </span>
</div>
```

When the content is ready, the app renders the content in place of the group.
The component keeps no state.

## MD3 tokens

| Part or state | Token |
| --- | --- |
| Fill | `surface-container-highest` |
| Text line | A bar 16 high in a line box of 24, the line height of `body-large`, so two bars are 8 apart; corner extra small (4). One line is 100 % wide; the last of several is 60 % |
| Block | Corner medium (12) |
| Circle | Corner full; the sizes of [Avatar](avatar.md) |
| Motion | Opacity 1 to 0.5 and back. Each half takes `--md-sys-motion-duration-long4` |

A skeleton on a `surface-container-highest` face cannot be seen. Do not use it
there.

## Density

None. A skeleton has the size of the content that it stands for, and that
content sets its own density. The text lines use the same size at 0 to -3.

## Keyboard

None. A skeleton takes no focus and has no state layer.

## Accessibility

Each skeleton has `aria-hidden="true"`. The group says `aria-busy="true"` and
has the name from the app. An app that wants to announce the end of loading
uses its own live region.

## Right-to-left, forced colors, reduced motion

- Right-to-left: the short last line is at the right end (logical start).
- Forced colors: each line, block and circle has a 1 px `GrayText` border.
- Reduced motion: `animation: none`. The fill stays at opacity 1.

## 390 px

Every shape is at most as wide as its parent. No sideways scroll.

## JavaScript off

The same. The animation is CSS.

## Canvas

See [material.md](../material.md#planned-batch-a-of-523). The canvas animates
the alpha of the fill from the injected clock, and the app gives the size.

## Tests that the code step needs

- HTML strings for each shape and for the group; every `None` case.
- Computed style: fill and corners in light and dark; `animation-name: none`
  under reduced motion; borders under forced colors.
- Accessibility tree: the group is busy and named; no skeleton is in it.
- No sideways scroll at 390, and right-to-left position of the last line.
