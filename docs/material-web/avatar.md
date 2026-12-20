# HTML Avatar

Status: planned, not implemented. Ported from the avatar of MD3 lists and
chips. Only the sizes 24 and 40 come from tokens of this repository. The
colors, the initials, the icon sizes and the size 56 are a design of Surface,
not a specification of Google. Read the
[shared design](../material-web.md) and the [plan](../component-expansion.md)
first.

An avatar shows a person or a thing as a small circle. It is passive.

## Types and builder

- `avatar<H: Host>(options: AvatarOptions<'_>) -> Option<Node<H>>`
- No custom element.
- `AvatarSize`: `Small` (24, the chip avatar), `Medium` (default, 40, the list
  avatar), `Large` (56, for the head of a detail page)

| `AvatarOptions` | Default | Notes |
| --- | --- | --- |
| `name` | Required | `AvatarName::Named(&str)` or `AvatarName::Decorative` |
| `image` | `None` | `Href` of the picture |
| `initials` | `None` | 1 or 2 grapheme clusters. The app chooses them; Surface has no name rules for a language |
| `icon` | Person symbol | Shown when there are no initials |
| `size` | `Medium` | |
| `data_attrs` | `[]` | Validated `data-*` attributes |

Use `Decorative` when the name is written next to the avatar.

Returns `None` for a blank `Named` value, blank initials or more than two
grapheme clusters, or invalid `data-*` attributes.

## HTML structure

```html
<span class="sm-avatar sm-avatar--medium" role="img" aria-label="Ada Lovelace">
  <span class="sm-avatar__fallback" aria-hidden="true">AL</span>
  <img class="sm-avatar__image" src="/u/ada.png" alt="">
</span>
```

A decorative avatar has `aria-hidden="true"` on the host and no `role`.

### Failed image

The image lies over the fallback. With an empty `alt`, an image that does not
load draws nothing, so the fallback shows, with no script. The code step must
show this in Chrome. A picture with transparent parts shows the fallback behind
them, so the app gives opaque pictures.

## MD3 tokens

| Part or state | Token |
| --- | --- |
| Face | Corner full |
| Fallback fill | `primary-container` |
| Initials and icon | `on-primary-container` |
| Initials type | Small: `label-small`. Medium: `title-medium`. Large: `title-large` |
| Icon size | Small: 16. Medium: 24. Large: 40 |
| Image | Covers the circle (`object-fit: cover`) |

No hover, focus, pressed, selected or disabled state. A control that holds an
avatar has those states, for example a link around it.

## Density

None. An avatar is content. The control around it keeps the 48 dp target.

## Keyboard

None.

## Accessibility

A named avatar is one image with the name. Its initials are not read.

## Right-to-left, forced colors, reduced motion

Initials keep their own text direction. Pictures are not mirrored. Forced
colors add a 1 px `CanvasText` border. There is no motion.

## 390 px

The size is fixed and does not shrink in a flex row.

## JavaScript off

The same.

## Canvas

See [material.md](../material.md#planned-batch-a-of-523). The canvas takes
decoded pixels in place of a URL.

## Tests that the code step needs

- HTML strings: image, initials, icon, named, decorative; every `None` case.
- Chrome: a missing picture shows the fallback; computed size, corner and
  colors in light and dark; forced colors border.
- Accessibility tree: one image with the name, or nothing.
