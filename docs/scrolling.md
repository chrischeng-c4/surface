# Scrollbars

Overflowing scroll containers paint overlay scrollbars inside the display list and handle thumb drag and track paging inside `Runtime` without platform dependencies.

## Geometry rules

- Pure functions in `surface::scrollbar` (`scrollbar_layout`, `page_offset`, `drag_offset`) compute bar geometry from `MicroDom`, `ComputedDom`, and `ScrollbarMetrics` (default: `thickness = 10.0`, `min_thumb = 24.0`, `page_fraction = 0.9`).
- Content extent reuses `surface::scroll_extent` (which skips `Position::Fixed` children and fitted absolute overlays).
- For `VirtualList`, the displayed position follows one rule: `place shown = application offset (VirtualListState) + runtime shift (style.scroll_y)`. Wheel, keys, focus reveal, accessibility, `Runtime::scroll_to`, and nested touch all read and write the runtime shift over the mounted rows as before. Only the scrollbar knows the whole-list range: its content height is `VirtualListOptions::total_height()`, and its offset is `state.scroll_offset + style.scroll_y` clamped to `[0, max_offset]`. `scroll_metrics` and `LayoutReport::node` continue to measure the mounted rows.
- Offsets are `f32`. For 10,000 rows of 40 px they are exact. Above roughly 16.7 million px (`2^24`), offsets advance in steps larger than 1 px, matching the rest of Surface's layout math. Changing offsets to `f64` is outside this change.
- The viewport rectangle is the scroller's `bounds` inset by `border_width`.
- An axis shows a bar only when `extent - bounds_len > 0.5` px.
- The vertical track occupies the right strip (`width = thickness`) and the horizontal track occupies the bottom strip (`height = thickness`). When both bars are present, each track shortens by `thickness` so they do not overlap.
- Thumb length is `clamp(track_len * bounds_len / extent, min(min_thumb, track_len), track_len)`.
- Thumb position maps `offset` in `[0, max_offset]` linearly onto `[0, track_len - thumb_len]`.

## Paint rules

- `DisplayList::compile_with_scrollbars` (and `compile_attributed_with_scrollbars`) emits scrollbar quads after the scroller's last non-fixed descendant in `paint_order`, clipped to `bounds ∩ clip` of the scroller.
- Each bar paints a track `PaintOp::Quad` followed by a thumb `PaintOp::Quad`, both with `radius = thickness / 2` and the scroller's `foreground` RGB:
  - Track base alpha: `0x1F`
  - Thumb base alpha: `0x80` (idle), `0xB0` (hover), `0xCC` (drag)
  - Both alphas scale by `entry.alpha / 255` with rounded integer division `(base * alpha + 127) / 255`. Zero alpha emits nothing.
- In attributed compilation, every scrollbar op is owned by the scroller `NodeId`.
- Existing `compile`, `compile_with_text`, `compile_with_interaction`, and `compile_attributed` entry points keep their signatures and produce byte-identical output.

## Input rules

- Scrollbar pointer routing runs before normal pointer dispatch in `Runtime`.
- Hit-testing inspects the topmost painted node at the pointer (respecting modal scope, `Position::Fixed` overlays, and nested scrollers). A descendant button over the track still yields to the scroller's track, while a fixed dialog or out-of-scope modal blocks it.
- `PointerDown` on a thumb starts a drag without changing focus or `pressed`. `PointerMove` computes `drag_offset` solely from the geometry saved at `PointerDown` (independent of intermediate re-render timing). `PointerLeave` does not end a drag. `PointerUp` and `Cancel` end the drag and keep the current offset. Removing the scroller on rebuild ends the drag without error.
- `PointerDown` on a track outside the thumb pages one `page_fraction * viewport` toward the pointer, clamped to `[0, max_offset]`, without changing focus.
- On a `VirtualList`, vertical thumb drag and track clicks compute the wanted offset in the whole list from the saved drag geometry or `page_offset` (using `options.max_scroll()` of the newest view to clamp). If the wanted offset equals the place currently shown (`state.scroll_offset + style.scroll_y`), nothing is sent. Otherwise the runtime resets its vertical shift (`style.scroll_y`) to `0`, keeps `style.scroll_x`, and sends `VirtualListEvent::Scrolled(offset)` through the list's internal bar handler (not `on_vertical_scroll`). Hit-testing stays unchanged from ordinary scroll areas, so a list behind a dialog never takes the press and clicking outside still closes the dialog. A disabled list that is hit takes the press and sends nothing; an active drag ends if the list becomes disabled, leaves the interaction scope, or loses interaction (`without_interaction`). On a `VirtualList` with `stick_to_bottom(true)`, dragging or clicking away from the end of the whole list (beyond `0.5 px`) pauses following for as long as the application offset and zero shift stay unchanged (even if mounted rows end at the lower edge of the viewport); dragging back to the end, wheel/key/touch movement, a new application offset, a position request, or `Latest` resumes normal following. Ordinary scroll containers (including disabled non-list areas) keep their existing scrollbar behavior.

## Visibility and timing

- `Runtime::set_scrollbar_visibility(ScrollbarVisibility::{Auto, Always, Never})` configures visibility globally (default `Auto`).
- `Node::persistent_scrollbar` keeps the bars of one scroll area at alpha `255` under `Auto`, for as long as its content overflows. The node needs a stable ID and `clip`. It asks for no frames. `Never` hides these bars too. A command menu at a point sets it.
- `Always` paints every overflowing scroller at full alpha. `Never` paints no scrollbars and ignores scrollbar pointer input.
- `Auto` shows a scroller at alpha `255` while hovered, dragged, or within `1000 ms` of activity (wheel, track click, drag, or track hover), then fades linearly to `0` over `200 ms` using the injected clock (`Runtime::set_time`). No `Instant`, `SystemTime`, threads, or timers are used.
- When no clock has ever been set, `Auto` shows active scrollbars without fading.
- Under `reduced_motion`, `Auto` steps from `255` to `0` at `1000 ms`.
- `Runtime::needs_frame()` returns `true` while any `Auto` scrollbar is inside its hold or fade window (including under reduced motion), and `false` once hidden or at rest.

# Touch fling and overscroll

A touch pan that owns a scroll region keeps moving after the finger lifts, and shows an overscroll effect at each end. This applies to regions that opt in with `horizontal_touch_scroll` or `vertical_touch_scroll`, to the vertical child of a horizontal drag, and to a multiline editor with its ancestor. Wheel, trackpad, scrollbar and keyboard scrolling do not change.

## Fling

- The runtime samples the finger velocity during a pan with the same estimator as drag (`drag_motion::Velocity`). A sample older than `100 ms` counts as zero.
- On release, a fling starts when the release speed is at least `50 px/s` and a clock was set with `Runtime::set_time`. The speed is capped at `8000 px/s`. Without a clock there is no fling, as for every other motion.
- The velocity decays exponentially with a time constant of `350 ms`: `v(t) = v0 * exp(-t / 0.35 s)`. The offset moves by `v0 * 0.35 s * (1 - exp(-dt / 0.35 s))` over a step `dt`. This is a closed form, so the result does not depend on the frame rate. The fling ends when the speed falls below `20 px/s`.
- `Runtime::needs_frame()` is `true` while a fling or an overscroll settle runs. The runtime moves the offset in `render`, before layout, from the clock of the last `set_time`.
- A new touch contact stops the fling at once and keeps the current offset. A different writer of the offset (a queued scroll, a wheel event, a rebuild that removes the region) also ends the fling and its value wins, as for a pan.
- A multiline editor consumes the fling first. The part it cannot use goes to the ancestor region, as it does during a drag. Other regions have no parent chain on touch, so a fling at the end only shows the overscroll effect.
- A nested sheet route (`on_nested_vertical_touch`) keeps its own contract: the runtime reports the release velocity to the app, and the app owns the sheet fling.
- Reduced motion does not change the distance of a fling. Content still moves, because the user asked for it.

## Overscroll

The effect is a **stretch**, as in Material 3 on Android 12 and later. A glow was not chosen: it adds a second paint layer and a color, and it looks less like the list.

- While the finger pulls past an end, the region stretches along the axis, anchored at the opposite edge. The stretch is `min(0.15, 0.5 * excess / viewport)` of the viewport length, where `excess` is the distance the finger went past the limit.
- When the finger lifts, or when a fling reaches an end with speed left, the stretch settles back to zero in `300 ms` with an ease-out curve `(1 - t)^2`. A fling that hits an end starts at `min(0.15, speed * 0.00004)` (`8000 px/s` or more gives the maximum).
- The stretch is a `PaintTransform` group (source = the viewport, destination = the stretched rectangle, clip = the viewport). It paints with `Runtime::render_extended`. `Runtime::render` returns a plain `DisplayList` that has no groups, so it keeps its output and shows no stretch.
- With `reduced_motion` the effect is off: the offset still clamps at the end and nothing stretches.
- The stretch never changes the scroll offset, the scrollbar geometry or the hit testing. It is only a paint effect.
