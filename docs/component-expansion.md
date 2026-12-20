# Component expansion

Status: planned. Nothing on this page is implemented unless the text says
that Surface has it today. Epic:
[issue 523](https://github.com/chrischeng-c4/surface/issues/523).

Surface gets 22 common components that it does not have yet. They are ported
with Material 3 (MD3), so that they and the 40 present families read as one
set. Other libraries only say which components and functions people need.
Surface takes no style, no text and no code from them.

## Port rule

Use the first step that works.

1. MD3 has the same or a close component: use its specification.
2. It does not: compose present MD3 components.
3. That is not enough: use only the MD3 foundations. The document says
   "design of Surface, not a specification of Google", and the coverage
   record says "foundations only".

The m3.material.io pages were not read for this document. A statement about
what Google specifies is marked **to confirm** unless this repository already
holds the value.

## Foundations

No component uses a fixed color value or a value outside this table.

| Foundation | Use |
| --- | --- |
| Color | Color roles (`--md-sys-color-*`, `Theme::colors`) |
| Type | Type roles (`--md-sys-typescale-*`, `typography`) |
| Shape | Shape scale: none, extra small 4, small 8, medium 12, large 16, extra large 28, full |
| Elevation | Levels 0 to 5 |
| State layers | Hover 8 %, focus 10 %, pressed 10 %, dragged 16 %. Focus ring 3 px |
| Motion | The MD3 motion springs (spatial and effects) and duration tokens |
| Density | 0 to -3 |
| Target | 48 dp on a coarse pointer |
| Icons | Material Symbols |

The canvas has a ripple. HTML has only the state layer, as for the present
families. The shared rules are in the
[MD3 UX Contract](md3-ux-contract.md).

## Components

"Rule" is the step of the port rule. "Today" was checked in the source of this
repository.

### Batch A: data display and navigation

| Component | Purpose | Rule and MD3 base | Today in Surface, and the difference |
| --- | --- | --- | --- |
| [Skeleton](material-web/skeleton.md) | Show the shape of content that loads | 3. `surface-container-highest` blocks, shape scale | Progress and loading indicators say that work runs. They do not keep the place of the content |
| [Empty state](material-web/empty-state.md) | Say that there is nothing, and what to do | 2. Symbol, title and body text, common buttons | The HTML `table` has an `empty_state` slot and an `empty_text`. There is no component to put in the slot |
| [Avatar](material-web/avatar.md) | Show a person or a thing as a circle | 2. The avatar of lists and chips | The canvas chips have `ChipLeading::Avatar` (24 dp). The list tokens have `AVATAR_SIZE` (40). Neither gives initials, and HTML has no avatar builder |
| [Tag](material-web/tag.md) | A short passive label | 2. Badge and chip, with no action | The canvas has `ListTrailing::Tag` inside a list row only. A chip has actions and focus; a badge marks another control |
| [Breadcrumbs](material-web/breadcrumbs.md) | Show the path to the page | 2. Text button state layer, `label-large`, chevron | Nothing |
| [Pagination](material-web/pagination.md) | Move between pages of a long result | 2. Icon buttons, native select, `body-small` | Nothing. Neither data table has a footer. The canvas `carousel_pagination` is dots for a carousel |
| [Description list](material-web/description-list.md) | Names with their values | 2. List spacing, label and body text, divider | A list row has a headline and a supporting text, not a term with a value, and HTML writes no `<dl>` |

The canvas builders are in [material.md](material.md#planned-batch-a-of-523).

### Batch B: structure

| Component | Purpose | Rule and MD3 base | Today in Surface, and the difference |
| --- | --- | --- | --- |
| Accordion | Sections that open and close | 2. Expandable list, card shape, spatial spring | The canvas `expandable_list` and the HTML list `children` (`<details>`) open one level of list rows. An accordion holds any content and can keep one section open |
| Stepper | Steps of a task and the current one | 3. Numbers in `primary` circles, divider lines, `error` role | Nothing |
| Tree | Nested items | 2. List selection and density, expand arrow, indent | `expandable_list` has one level. A tree has any depth and tree keyboard rules |
| Split pane | Two areas with a movable border | 2. Pane and drag handle (**to confirm**) | `surface_app::SplitPane` exists for the canvas: a plain 6 px separator with a pointer drag. It has no Material handle and no keyboard step. HTML has nothing |

### Batch C: advanced input

| Component | Purpose | Rule and MD3 base | Today in Surface, and the difference |
| --- | --- | --- | --- |
| Popover | Free content next to a control | 2. Container of the rich tooltip and the menu | `tooltip` (rich) holds a title, text and an action. `menu` holds commands. Neither holds free content. First in the batch, because Autocomplete uses it |
| Autocomplete | A field that suggests values | 1. Text field and menu (**to confirm** which MD3 page) | HTML `search` is a combobox for queries. HTML `select` is a native `<select>`. The canvas `scroll_choice_field` completes typed text from a short list |
| Number field | Type or step a number | 2. Text field and icon buttons | `TextFieldKind::Number` has no step buttons of the component. `scroll_field` is a wheel |
| Token input | A field that holds several values | 2. Text field and input chips | Input chips, `chip_grid` and chip reorder exist. No field joins them with an editor |
| File upload | Choose or drop files | 2. Outlined card, button, linear progress, list | Nothing |

### Batch D: content and others

| Component | Purpose | Rule and MD3 base | Today in Surface, and the difference |
| --- | --- | --- | --- |
| Code block | Show code and copy it | 3. `surface-container`, copy icon button | Nothing |
| Diff view | Show changed lines | 3. Code block, color roles and a sign | Nothing |
| Prose | Style long text from the app | 3. Type roles, divider, table | Nothing |
| Timeline | Events in order | 3. List, divider line, `primary` marker | Nothing |
| Rating | Give or show a score | 2. Toggle icon buttons with radio keyboard | Nothing |
| Command palette | Find and run a command | 1. Search view, list and dialog scrim | `command_menu` is anchored to a button. HTML `search` with `View` filters suggestions. Neither is a dialog with a key that opens it |

## Names in other libraries

From the public component lists of
[Angular Material](https://material.angular.dev/components/categories),
[Ant Design](https://ant.design/components/overview/),
[MUI](https://mui.com/material-ui/all-components/) and
[Blueprint](https://blueprintjs.com/docs/). "-" means that no matching name is
known. The pages were not checked one by one.

| Surface | Angular Material | Ant Design | MUI | Blueprint |
| --- | --- | --- | --- | --- |
| Skeleton | - | Skeleton | Skeleton | Skeleton class |
| Empty state | - | Empty | - | NonIdealState |
| Avatar | - | Avatar | Avatar | - |
| Tag | Chips | Tag | Chip | Tag |
| Breadcrumbs | - | Breadcrumb | Breadcrumbs | Breadcrumbs |
| Pagination | Paginator | Pagination | Pagination | - |
| Description list | - | Descriptions | - | - |
| Accordion | Expansion panel | Collapse | Accordion | Collapse |
| Stepper | Stepper | Steps | Stepper | - |
| Tree | Tree | Tree | Tree View (MUI X) | Tree |
| Split pane | - | Splitter | - | - |
| Popover | - | Popover | Popover | Popover |
| Autocomplete | Autocomplete | AutoComplete | Autocomplete | Suggest |
| Number field | - | InputNumber | Number Field | NumericInput |
| Token input | Chips | Select (tags) | Autocomplete (multiple) | TagInput |
| File upload | - | Upload | - | FileInput |
| Code block | - | Typography | - | Code, Pre |
| Diff view | - | - | - | - |
| Prose | - | Typography | Typography | Running text |
| Timeline | - | Timeline | Timeline (MUI Lab) | - |
| Rating | - | Rate | Rating | - |
| Command palette | - | - | - | Omnibar |

## Left out

| What | Why |
| --- | --- |
| Box, grid and stack | `Style` and CSS cover layout |
| Charts, editable spreadsheet, scheduler | Too large. A separate decision |
| Form validation, data fetching, routing | They belong to the framework. See [decision 0004](decisions/0004-weave-and-surface.md) |
| Watermark, border effects, QR code, mentions, transfer list, product tour | Outside the scope of the epic |

## Order

Each batch goes HTML, then desktop canvas, then browser canvas (WASM), and is
complete before the next batch starts. Popover is the first component of
batch C. **Code starts after
[issue 504](https://github.com/chrischeng-c4/surface/issues/504) is
complete**, so that two pieces of work do not change the same style sheets and
checks. Documents and boards start now.
