//! A command menu at a point is as high as its rows, also when a label wraps.

use surface::{Length, Node, Rect, Role, Style};
use surface_app::{Application, Runtime, View};
use surface_material::{CommandMenuEntry, CommandMenuItem, MenuAtOptions, Theme};
use surface_wgpu::TextSystem;

const WINDOW: (f32, f32) = (800., 600.);

struct App {
    point: (f32, f32),
    typeahead: bool,
}

fn entry(id: &'static str, label: &'static str) -> CommandMenuEntry<'static, ()> {
    CommandMenuEntry::Item(CommandMenuItem {
        id,
        label,
        leading_icon: None,
        trailing_icon: None,
        disabled: false,
        on_press: (),
    })
}

impl Application for App {
    type Message = ();
    fn update(&mut self, _: ()) {}
    fn view(&self) -> View<()> {
        let mut options = MenuAtOptions::new("menu", "Actions", self.point);
        options.viewport = Some(WINDOW);
        options.preferred_width = 120.;
        let entries = [
            entry("settings", "Workspace settings"),
            entry("close", "Close"),
        ];
        let theme = Theme::dark();
        let menu = if self.typeahead {
            theme.command_menu_at_with_typeahead(options, entries, |_| (), ())
        } else {
            theme.command_menu_at(options, entries, ())
        };
        View::new(
            Node::new(Role::Window, "App").styled(Style::column().height(Length::Percent(1.))),
        )
        .children([menu])
    }
}

/// The bounds of the menu, its wrapped row and its last row after one frame.
fn first_frame(point: (f32, f32), typeahead: bool) -> (Rect, Rect, Rect) {
    let mut text = TextSystem::default();
    let mut runtime = Runtime::new(App { point, typeahead }).unwrap();
    runtime
        .render_extended(WINDOW.0, WINDOW.1, &mut text)
        .unwrap();
    let bounds = |id: &str| {
        let node = runtime.dom().by_id(id).unwrap();
        runtime.computed().unwrap().nodes[node.index()].bounds
    };
    (bounds("menu"), bounds("settings"), bounds("close"))
}

#[test]
fn a_menu_with_a_wrapped_label_is_as_high_as_its_rows() {
    for typeahead in [false, true] {
        let (menu, wrapped, last) = first_frame((20., 20.), typeahead);
        assert!(wrapped.height > 48., "the label wraps: {wrapped:?}");
        assert!(
            last.y + last.height <= menu.y + menu.height,
            "typeahead {typeahead}: {last:?} is cut by {menu:?}"
        );
    }
}

#[test]
fn a_menu_with_a_wrapped_label_opens_above_when_its_rows_do_not_fit_below() {
    // Below the point there is room for two one-line rows (112), not for the
    // wrapped one (136).
    for typeahead in [false, true] {
        let point = (20., 460.);
        let (menu, _, last) = first_frame(point, typeahead);
        assert!(
            menu.y + menu.height <= point.1,
            "typeahead {typeahead}: {menu:?} is not above the point"
        );
        assert!(last.y + last.height <= menu.y + menu.height);
    }
}
