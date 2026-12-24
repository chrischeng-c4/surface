use surface::{Node, Role};
use surface_app::{Application, EditKey, Event, Key, KeyPress, Modifiers, Roving, Runtime, View};

#[derive(Clone, Copy)]
enum Message {
    Open,
    Close,
    Choose,
}

#[derive(Default)]
struct Menus {
    enabled: bool,
    open: bool,
    opens: usize,
    choices: usize,
}

impl Application for Menus {
    type Message = Message;

    fn update(&mut self, message: Message) {
        match message {
            Message::Open => {
                self.open = true;
                self.opens += 1;
            }
            Message::Close => self.open = false,
            Message::Choose => self.choices += 1,
        }
    }

    fn view(&self) -> View<Message> {
        let opt_in = |view: View<Message>| {
            if self.enabled {
                view.menu_keyboard_navigation()
            } else {
                view
            }
        };
        let opener = opt_in(View::new(Node::new(Role::Button, "Open").id("open")))
            .menu_expanded(self.open)
            .on_press(Message::Open);
        let nested = opt_in(View::new(Node::new(Role::Menu, "Child").id("child")))
            .roving(Roving::vertical(false))
            .children([item("nested", "Étage")]);
        let panel = opt_in(View::new(Node::new(Role::Menu, "Commands").id("commands")))
            .roving(Roving::vertical(false))
            .children([
                item("copy", "Copy"),
                nested,
                View::new(
                    Node::new(Role::MenuItem, "Éditer")
                        .id("disabled")
                        .disabled(true),
                )
                .focus_disabled_menu_item(),
                item("pin", "Épingler"),
                item("name", "名稱"),
            ])
            .modal_overlay(Message::Close)
            .modal_initial_focus("copy")
            .modal_focus_fallback("open");
        View::new(Node::new(Role::Window, "Test"))
            .children(std::iter::once(opener).chain(self.open.then_some(panel)))
    }
}

fn item(id: &str, name: &str) -> View<Message> {
    View::new(Node::new(Role::MenuItem, name).id(id)).on_press(Message::Choose)
}

fn runtime(enabled: bool) -> Runtime<Menus> {
    let mut runtime = Runtime::new(Menus {
        enabled,
        ..Menus::default()
    })
    .unwrap();
    runtime
        .dispatch(Event::FocusNext { reverse: false })
        .unwrap();
    assert_eq!(runtime.focused(), Some("open"));
    runtime
}

fn key(key: Key) -> KeyPress {
    KeyPress::new(key, Modifiers::default())
}

fn edit(key: EditKey) -> Event {
    Event::Edit {
        key,
        extend: false,
        by_word: false,
    }
}

#[test]
fn closed_menu_arrows_activate_the_opener_and_enter_at_the_first_item() {
    for (logical, direct) in [(Key::ArrowUp, EditKey::Up), (Key::ArrowDown, EditKey::Down)] {
        let mut rt = runtime(true);
        assert!(rt.key(&key(logical.clone())).unwrap());
        assert_eq!(rt.app().opens, 1);
        assert_eq!(rt.focused(), Some("copy"));
        assert!(rt.dispatch(Event::Cancel).unwrap());
        assert!(rt.dispatch(edit(direct)).unwrap());
        assert_eq!(rt.app().opens, 2);
        assert_eq!(rt.focused(), Some("copy"));

        let mut rt = runtime(false);
        assert!(!rt.key(&key(logical)).unwrap());
        assert!(!rt.dispatch(edit(direct)).unwrap());
        assert_eq!(rt.app().opens, 0);
    }
}

#[test]
fn letters_cycle_within_the_current_menu_without_activating_or_taking_ime_text() {
    let mut rt = runtime(true);
    rt.activate("open").unwrap();
    for (letter, target) in [
        ("é", "disabled"),
        ("É", "pin"),
        ("é", "disabled"),
        ("名", "name"),
    ] {
        assert!(rt.key(&key(Key::Character(letter.to_owned()))).unwrap());
        assert_eq!(rt.focused(), Some(target));
    }
    assert!(!rt.dispatch(Event::Text("Copy".into())).unwrap());
    let shortcut = KeyPress::new(
        Key::Character("c".into()),
        Modifiers {
            control: true,
            ..Modifiers::default()
        },
    );
    assert!(!rt.key(&shortcut).unwrap());
    assert_eq!(rt.focused(), Some("name"));
    assert_eq!(rt.app().choices, 0);

    let mut rt = runtime(false);
    rt.activate("open").unwrap();
    assert!(!rt.key(&key(Key::Character("名".into()))).unwrap());
    assert_eq!(rt.focused(), Some("copy"));
}

#[test]
fn held_arrows_and_modified_navigation_do_not_reopen_or_activate_a_menu() {
    let mut rt = runtime(true);
    assert!(rt.key(&key(Key::ArrowDown).with_repeat(true)).unwrap());
    assert_eq!(rt.app().opens, 0);
    for (extend, by_word) in [(true, false), (false, true)] {
        assert!(!rt
            .dispatch(Event::Edit {
                key: EditKey::Down,
                extend,
                by_word
            })
            .unwrap());
    }
    assert_eq!(rt.focused(), Some("open"));
    assert_eq!(rt.app().opens, 0);
    assert!(rt.key(&key(Key::ArrowDown)).unwrap());
    assert_eq!(rt.app().opens, 1);
    for input in ["", "1", "Éd", "字串", "Z"] {
        assert!(
            !rt.key(&key(Key::Character(input.into()))).unwrap(),
            "{input:?}"
        );
        assert_eq!(rt.focused(), Some("copy"));
    }
    assert_eq!(rt.app().choices, 0);
}

#[test]
fn a_disclosure_or_already_open_trigger_never_borrows_the_closed_menu_shortcut() {
    struct Button(Node, usize);
    impl Application for Button {
        type Message = ();
        fn update(&mut self, (): ()) {
            self.1 += 1;
        }
        fn view(&self) -> View<()> {
            View::new(Node::new(Role::Window, "Test")).children([View::new(
                self.0.clone().id("trigger"),
            )
            .on_press(())
            .menu_keyboard_navigation()])
        }
    }
    for node in [
        Node::new(Role::Checkbox, "Toggle"),
        Node::new(Role::Button, "Details").disclosure_expanded(false),
        Node::new(Role::Button, "Commands").menu_expanded(true),
    ] {
        let mut rt = Runtime::new(Button(node, 0)).unwrap();
        rt.dispatch(Event::FocusNext { reverse: false }).unwrap();
        assert_eq!(rt.focused(), Some("trigger"));
        assert!(!rt.key(&key(Key::ArrowUp)).unwrap());
        assert_eq!(rt.app().1, 0);
    }
}

#[test]
fn the_menu_keys_reach_an_item_that_folds_a_part_of_its_menu() {
    #[derive(Default)]
    struct Tabs {
        quiet_open: bool,
        toggles: usize,
    }
    impl Application for Tabs {
        type Message = bool;
        fn update(&mut self, fold: bool) {
            if fold {
                self.quiet_open = !self.quiet_open;
                self.toggles += 1;
            }
        }
        fn view(&self) -> View<bool> {
            let row = |id, name| {
                View::new(Node::new(Role::MenuItem, name).id(id)).on_press(id == "quiet-fold")
            };
            let fold = row("quiet-fold", "Quiet, 44 tabs").disclosure_expanded(self.quiet_open);
            let quiet = self.quiet_open.then(|| row("notes", "Notes"));
            View::new(Node::new(Role::Window, "Test")).children([View::new(
                Node::new(Role::Menu, "Tabs").id("tabs"),
            )
            .menu_keyboard_navigation()
            .roving(Roving::vertical(false))
            .children([row("build", "Build"), fold].into_iter().chain(quiet))])
        }
    }
    fn state(rt: &Runtime<Tabs>) -> (Option<bool>, bool) {
        let (_, node) = rt
            .dom()
            .iter()
            .find(|(_, node)| node.stable_id() == Some("quiet-fold"))
            .unwrap();
        (node.expanded_state(), node.has_menu_popup())
    }

    let mut rt = Runtime::new(Tabs::default()).unwrap();
    rt.dispatch(Event::FocusNext { reverse: false }).unwrap();
    assert_eq!(rt.focused(), Some("build"));
    assert_eq!(state(&rt), (Some(false), false));
    for (event, target) in [
        (edit(EditKey::Down), "quiet-fold"),
        (edit(EditKey::Up), "build"),
        (edit(EditKey::End), "quiet-fold"),
        (edit(EditKey::Home), "build"),
    ] {
        assert!(rt.dispatch(event).unwrap());
        assert_eq!(rt.focused(), Some(target));
    }
    assert!(rt.key(&key(Key::Character("q".into()))).unwrap());
    assert_eq!(rt.focused(), Some("quiet-fold"));
    assert_eq!(rt.app().toggles, 0);

    // The item keeps the focus, and the keys reach the rows that it shows.
    rt.dispatch(Event::Activate).unwrap();
    assert_eq!(rt.app().toggles, 1);
    assert_eq!(rt.focused(), Some("quiet-fold"));
    assert_eq!(state(&rt), (Some(true), false));
    assert!(rt.dispatch(edit(EditKey::Down)).unwrap());
    assert_eq!(rt.focused(), Some("notes"));
    assert!(rt.dispatch(edit(EditKey::Up)).unwrap());
    rt.dispatch(Event::Activate).unwrap();
    assert_eq!(rt.app().toggles, 2);
    assert_eq!(state(&rt), (Some(false), false));
}
