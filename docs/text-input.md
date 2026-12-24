# Chinese input and controlled editing

`view(state)` still describes committed application state. Each writable
text field must have an `on_input` handler. A read-only field can omit it
when `TextOptions::read_only` is set. The runtime rejects an unbound writable
field rather than keeping a second, hidden application value.

`TextEditor` keeps selection, undo history and active composition outside
the application value. Preedit updates paint a temporary replacement at
the saved selection. They do not call `Application::update`, unless the
field has an [`on_composition`](#composed-text-viewon_composition) handler.
A commit replaces that selection once. Cancel and blur discard uncommitted
text.
An IME event with a stable field ID cannot follow focus into another field.

Editing uses UTF-8 byte offsets on grapheme boundaries. Browser UTF-16
selection offsets are converted at the bridge. Backspace, delete,
selection replacement, navigation, undo and redo use the same Rust model.
Read-only, multiline and grapheme limits are field options. Selection,
preedit underline and caret use the glyph geometry used for GPU text.

## Password fields and input hints

`surface::TextInputHints` describes a text input. Put it on the input node
with `Node::text_input_hints`, or on a Material field with
`TextFieldTheme::with_input_hints`. The default changes nothing.

- `password(PasswordMode::Hidden)` draws one dot for each grapheme, also
  during composition. `PasswordMode::Shown` draws the value. The app owns
  the switch between them, for example with a trailing eye button.
- A password field never copies or cuts, hidden or shown. Paste and typing
  work. `Runtime::selected_text` returns `None` for it. The rule does not
  depend on the shown state, so a stray copy cannot leak a revealed secret.
- While hidden, the runtime keeps the value out of the MicroDOM. The node
  holds dots, so accessibility, devtools and paint never see the value.
  `Application::update` still receives it, and `Runtime::editor` still
  holds it. A replay redacts the text and keys typed into a password field.
  It leaves a composition out and marks the recording incomplete.
- macOS accessibility publishes a password input role. The web host edits
  in an `<input type="password">` (`type="text"` while shown).
- `input_mode`, `enter_key_hint`, `autocomplete` and `spellcheck` set the
  attributes of the web host element. Without them, autocomplete stays
  `off` and spellcheck stays off, as before. The native host does not use
  them, except that it tells the OS IME about a password.

## Composed text (`View::on_composition`)

A field draws its composed text itself. An application that draws it in
another way, for example a terminal in its grid of cells, reads it with an
optional handler on the text input:

```rust,ignore
impl<M> View<M> {
    pub fn on_composition(
        self,
        handler: impl Fn(Option<Composition>) -> M + 'static,
    ) -> Self;
}
```

`Composition` is the type that `TextEditor::composition()` returns:

- `text` is the composed text. It is never empty in a message.
- `selection` is the part that the input method marks, as two UTF-8 byte
  offsets into `text`, on grapheme boundaries. Two equal offsets are a cursor.
  `None` means that the input method hides its cursor. Only a native host
  sends it. Hosts send the start first. The offsets are not cells, characters
  or UTF-16 units.
- `replacement` is the byte range of the field's value that the confirmed text
  will replace. It is empty when nothing was selected.

**When it runs**

- With `Some` when the composed text or its marked range changes. The same
  state twice gives one message. A frame, a rebuild or an answer of the
  application alone never gives one.
- With `None` once when the composition ends. So each group of `Some` messages
  is followed by exactly one `None`. A composition ends when
  - the text is confirmed, or the user cancels or deletes all of it;
  - the field or the window loses the focus;
  - the field is removed, parked, disabled or made read-only;
  - the application gives the field another value.
- A composition that never had text gives no message. Neither does text that
  arrives with no composition before it, such as an emoji from a palette.

**Order of a confirmation.** `on_composition(None)` comes first, then
`on_input` with the new value. This is the same on each host:

- winit sends an empty preedit and then the commit, as two events. The empty
  preedit gives `None`; the commit gives `on_input`. A frame can lie between
  them, and it shows the field without the text.
- A browser sends the commit with no empty preedit before it. Both messages run
  before one rebuild, so no frame lies between them. When a part was marked,
  Chrome first moves the cursor to the end of the text. That is one more `Some`
  before the `None`. This was checked in Chrome only. Other browsers can send
  other states in between.

Why this order: at the empty preedit nobody knows yet if a commit follows, or
if the user has deleted the text. If `None` waited for the answer, a cancelled
composition would stay on the screen. If `on_input` came first, the order would
differ between the hosts, and a terminal would show the text twice.

A confirmation that does not change the value, for example in a field that is
full, gives `None` and no `on_input`.

**Order with other messages.** A press or a focus change that ends a
composition sends `None` before the message of the control. The hook
`Application::focus_changed` is no message. It runs earlier, when the focus
moves.

**The application's answer.** The view is built again after each message, and
the composition goes on if the field keeps its stable ID, its value and the
focus. An answer that ends the composition, for example with another value,
gives the one `None` and nothing more. The input method does not know that, so
its next event starts a new composition at the caret.

If the field is gone, the handler of the last view that had it sends the
`None`. A handler that the view drops during a composition gets that `None`
too. A field that gets its handler during a composition hears of it with the
next event of the input method.

**What an application should not do**

- Do not send composed text to a program, save it or put it in the value of the
  field. It is not input yet. Only `on_input` has confirmed text.
- Do not change the value or move the focus in the answer. Between `None` and
  the commit of a native host, this can move or lose the confirmed text.
- Do not read `None` as "confirmed". It also means "cancelled".
- Composed text of a password field is a secret, like its value.

The handler does not change what the field draws. The field still draws its
composed text and an underline in its own text color, and the candidate window
follows its caret.

## Caret blink

The caret of the focused field blinks with a half period of 500 ms. The
macOS host uses `NSTextInsertionPointBlinkPeriodOn` when the user has set
it. `Runtime::set_caret_blink_interval` changes it; `None` keeps the caret
solid. The phase restarts, with the caret visible, after each edit, caret
move or press. The caret stays solid during composition, with reduced
motion, and before the host calls `Runtime::set_time`.

A blink does not set `needs_frame`. A host renders again at
`Runtime::caret_blink_deadline_ms`, on the same clock as `set_time`.

## Double and triple click

A double click selects the word under the pointer. A triple click (or more)
selects the logical line, which is the whole value in a single-line field.
A drag after either one extends by the same unit. A hidden password selects
its whole value, so the word boundaries stay private.

Words follow Unicode UAX #29 (`unicode-segmentation`). Emoji sequences and
flags stay whole. It has no dictionary: a Han or Hiragana double click
selects one character. A dictionary segmenter would add a large dependency.

The count comes from `PointerInput::click_count`. A host that sends
`Event::PointerDown` without raw pointer input calls
`Runtime::set_click_count` first. A replay does not record the count, so it
replays a double click as two single clicks. Touch has no double tap.

## Hosts

The native host enables winit IME only for an editable text field. It sends
the caret rectangle to `set_ime_cursor_area`, and routes preedit/commit
events to the field that owns the IME session. Native clipboard commands
use the OS clipboard through arboard.

When the window becomes inactive, the native host calls
`Runtime::window_deactivated`. It dispatches `Event::Blur`, which cancels
the composition and drops the focus, and it remembers the focused node.
When the window is active again, `Runtime::window_activated` gives that
node the focus back, with its selection, scroll position and focus ring as
before. A focus request or a press on another place wins over the memory.
The web host does not call these methods. It dispatches `Event::Blur` when
the browser window loses focus, so no node has the focus after it returns.

`ImeSession` (`crates/surface-platform/src/ime_session.rs`) routes native OS
preedit and commit events to the field that owns the platform IME session, with
distinct transition rules:

- **`None -> Some(id)` (initial focus or reactivation after blur):** binds
  `owner` to `id` immediately (`awaiting_switch_enable = false`). Because macOS
  `winit` does not reliably re-emit `Ime::Enabled` when a window becomes active
  again, waiting for `Ime::Enabled` here would drop subsequent IME preedit and
  commit events.
- **`Some(old) -> Some(new)` (direct switch between editable fields):** clears
  `owner = None` and sets `awaiting_switch_enable = true` (while emitting
  `[false, true]` to restart the OS IME session), dropping any late preedit or
  commit from `old` until `Ime::Enabled` arrives for `new`.
- **`Some(id) -> None` (blur) and `Ime::Disabled`:** clears `owner` so late
  commits after blur are dropped.

The native host calls `set_ime_cursor_area` only when the area or the window
scale changes. It syncs text input after each event and frame, and each call
goes to the OS on the same thread. The host sends the area again after IME
input is switched on or off, because a platform can drop it then.

### macOS Command chords under non-Latin IMEs

On macOS (`crates/surface-platform/src/macos_key_layout.rs`), when a key press
has a non-ASCII or unidentified logical key under a non-Latin or CJK input
source (such as Zhuyin, where physical `C` reports `"ㄏ"`),
`shortcut_character` translates the physical scancode using Carbon's
`TISCopyCurrentASCIICapableKeyboardLayoutInputSource` and `UCKeyTranslate`
without changing the active input source.

In `Runtime::key_stroke` (`crates/surface-app/src/key_stroke.rs`):

- Control and Option-as-Meta chords translate for both `Runtime::key` and
  `Runtime::shortcut`.
- Command (`mods.meta && !mods.control && !mods.alt`) chords translate for both
  window `.shortcut(...)` handlers and `default_action`, so standard text-input
  clipboard and edit chords (`⌘C`, `⌘V`, `⌘X`, `⌘A`, `⌘Z`, `⇧⌘Z`, `⌘Y`) work
  under Zhuyin and other non-Latin IMEs.

A focused text field reserves clipboard chords before application shortcuts
run. When a view owns its selection, use `View::translate_command_keys()`
with `on_key` to handle Command-C and Command-V on its own content. Surface
passes a single printable ASCII layout key to that handler when available.
A handler that returns `None` leaves field editing and application shortcuts
in their usual order. Other views keep the logical key. The IME still owns
every press during composition.

An app that wants to copy a string it owns, such as a chat reply, uses
`surface_platform::Clipboard`. Create it once with `Clipboard::system()`,
keep it in the app state, and call `set_text` from `update`. `get_text`
reads it back. Both return `Result<_, ClipboardError>`. The handle is
`Clone + Send + Sync` and needs no host. Tests use `Clipboard::memory()`.
On the web `system()` returns `ClipboardError::Unsupported`.

The web host uses a transparent textarea to receive browser input,
composition and clipboard events. It is positioned at the GPU caret, so
the browser can anchor its candidate popup. It does not paint the UI.
It reads composed text from `compositionupdate` and reports it at the `input`
event that follows. Only then does the textarea have the new selection.
The bridge leaves browser composition untouched, prevents duplicate
commits, and routes deletion/undo through the Rust grapheme editor.

The bundled Noto Sans CJK TC font covers traditional and simplified
Chinese and phonetic composition text. It is distributed under the SIL
Open Font License. Its pinned source and hashes are in `provenance.json`.

## Evidence and remaining gate

The Rust editor tests cover composition isolation, clear-before-commit,
cancellation, replacement, stale field IDs, grapheme deletion, undo/redo,
UTF-16 conversion and field constraints. The font test checks real CJK
glyph IDs and shaped caret/selection geometry.

The `ime` suite of `cargo xtask web e2e`
([`e2e/src/ime.rs`](../e2e/src/ime.rs)) exercises Chrome's actual composition event
pipeline through `Input.imeSetComposition` and `Input.insertText`. It
checks preedit, commit, replacement, cancellation, deletion and undo/redo.
It also checks that the input host is at the drawn caret. This is a browser
engine journey; it is not proof of a native OS candidate-popup journey.

On macOS, a visible native window showed `中文輸入測試`, moved the caret,
deleted `測`, then restored it with Command-Z. Paste used the normal native
clipboard path. The computer-use tool timed out when entering physical
letter keys after switching input sources. Therefore native Chinese IME
composition and the visible OS candidate popup remain **unverified**.
Windows/Linux IME and mobile soft keyboards also need runtime evidence.

A later own-window AppKit integration attempt selected the installed
`com.apple.inputmethod.TCIM.Zhuyin` source and obtained the GPU caret at
`[68, 452, 1, 24]`. Synthesized NSEvents produced no winit preedit event.
The bounded test timed out and failed. It captured no candidate window.
This attempt adds no native composition acceptance. The prototype is not
part of the framework API. Physical input still needs a real OS journey.

An empty native preedit can precede either commit or cancellation. The
editor preserves the replacement range for an immediate commit, while
allowing the next ordinary key when no commit follows. A regression test
covers both sequences.

## Scroll fixture

The showcase has a scroll fixture for checking the caret, the hidden textarea
and the candidate panel after a container scrolls. Open the showcase as
described in `docs/web-build.md`.

- `scroll-fixture` is a clip container, 160 px high.
- `scroll-first` is a button above the field, inside the container.
- `scroll-name` is a text field below the visible part of the container.

To reveal the field, press Tab from `dark-mode` twice. Focus reveal then
scrolls the container. You can also wheel over `scroll-fixture`.

The existing `name` field is unchanged. #51 can rerun its real-input scroll
steps with these ids. This fixture is not browser qualification.
