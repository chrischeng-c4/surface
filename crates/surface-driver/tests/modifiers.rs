//! A Driver test sends modifier changes by the public host call (issue #497).
use surface::{Length, Node, Role, Style};
use surface_app::{Application, Event, Modifiers, View};
use surface_driver::Driver;

#[derive(Default)]
struct App(Vec<Modifiers>);

impl Application for App {
    type Message = Modifiers;
    fn update(&mut self, message: Modifiers) {
        self.0.push(message);
    }
    fn view(&self) -> View<Modifiers> {
        View::new(
            Node::new(Role::Group, "Terminal").id("term").styled(
                Style::column()
                    .width(Length::Px(200.))
                    .height(Length::Px(100.)),
            ),
        )
        .on_modifiers_change(|input| Some(input.modifiers))
    }
}

#[test]
fn a_driver_sends_modifiers_through_the_runtime() {
    let mut driver = Driver::new(App::default(), (400., 300.)).unwrap();
    driver
        .runtime_mut()
        .dispatch(Event::PointerMove { x: 20., y: 20. })
        .unwrap();
    let held = Modifiers {
        meta: true,
        ..Modifiers::default()
    };
    assert!(driver.runtime_mut().dispatch_modifiers(held).unwrap());
    driver.render_frame().unwrap();
    assert_eq!(driver.app().0, [held]);
}
