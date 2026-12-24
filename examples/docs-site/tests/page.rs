//! The one app type and the one message type of the pages (issue 599).

use std::any::TypeId;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::path::Path;
use std::rc::Rc;

use surface::{Node, Role, Style, TextMeasurer};
use surface_app::{
    AnimationFrame, AnimationUpdate, Application, Event, FrameInput, FramePress,
    InputAnimationUpdate, Queue, Runtime, View,
};
use surface_docs_site::{
    demos,
    home::HomeApp,
    scene::{self, Message, Page, Scene, StoryApp},
    stories,
    template::Selection,
};

struct Fonts;

impl TextMeasurer for Fonts {
    fn measure(&mut self, text: &str, font: f32, width: Option<f32>) -> (f32, f32) {
        let natural = text.chars().count() as f32 * font * 0.6;
        let limit = width.unwrap_or(natural).max(font);
        (natural.min(limit), font * 1.5)
    }
}

/// Runs `$test::<Scene>()` for the scene of each family.
macro_rules! each_scene {
    ($test:ident) => {{
        $test::<demos::buttons::ButtonScene>();
        $test::<demos::checkbox::CheckboxScene>();
        $test::<demos::dialogs::DialogsScene>();
        $test::<demos::menus::MenusScene>();
        $test::<demos::switch::SwitchScene>();
        $test::<demos::tabs::TabsScene>();
        $test::<demos::text_fields::TextFieldScene>();
        7
    }};
}

#[test]
fn each_scene_and_the_home_page_have_the_one_message_type() {
    fn same<S: Scene>() {
        let family = S::STORY.family;
        assert_eq!(
            TypeId::of::<S::Message>(),
            TypeId::of::<Message>(),
            "{family}: another message type compiles the runtime once more"
        );
    }
    assert_eq!(each_scene!(same), stories::ALL.len(), "a family is missing");
    assert_eq!(
        TypeId::of::<<HomeApp as Application>::Message>(),
        TypeId::of::<Message>()
    );
}

#[test]
fn a_message_gives_its_value_back_for_its_own_type_only() {
    let message = Message::new(String::from("typed"));
    assert_eq!(message.clone().get::<String>().as_deref(), Some("typed"));
    assert_eq!(message.get::<bool>(), None);
}

/// An app that writes down each call.
struct Recorder(Rc<RefCell<BTreeSet<&'static str>>>);

impl Recorder {
    fn note(&self, name: &'static str) {
        self.0.borrow_mut().insert(name);
    }
}

impl Application for Recorder {
    type Message = Message;

    fn update(&mut self, message: Message) {
        assert_eq!(message.get(), Some("pressed"));
        self.note("update");
    }

    fn attach_queue(&mut self, _: Queue<Message>) {
        self.note("attach_queue");
    }

    fn viewport_changed(&mut self, width: f32, height: f32) -> bool {
        assert_eq!((width, height), (300., 200.));
        self.note("viewport_changed");
        true
    }

    fn wake(&mut self) {
        self.note("wake");
    }

    fn observes_frame_input(&self) -> bool {
        self.note("observes_frame_input");
        true
    }

    fn animation_frame_with_press_detail(
        &mut self,
        _: AnimationFrame<'_>,
        _: FrameInput<'_>,
        _: Option<&str>,
        _: Option<FramePress<'_>>,
        _: Option<&str>,
    ) -> InputAnimationUpdate {
        self.note("animation_frame_with_press_detail");
        InputAnimationUpdate {
            animation: AnimationUpdate::default(),
            suppress_touch_activation: false,
        }
    }

    fn view(&self) -> View<Message> {
        self.note("view");
        let button = Node::new(Role::Button, "press")
            .id("press")
            .styled(Style::column());
        View::new(button).on_press(Message::new("pressed"))
    }
}

/// The methods in the `impl Application for` blocks of one file, by app.
fn methods(file: &str) -> Vec<(String, BTreeSet<String>)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
    let text = std::fs::read_to_string(&path).unwrap();
    syn::parse_file(&text)
        .unwrap()
        .items
        .into_iter()
        .filter_map(|item| {
            let syn::Item::Impl(block) = item else {
                return None;
            };
            let (_, of, _) = block.trait_.as_ref()?;
            if of.segments.last()?.ident != "Application" {
                return None;
            }
            let syn::Type::Path(app) = &*block.self_ty else {
                return None;
            };
            let names = block.items.iter().filter_map(|item| match item {
                syn::ImplItem::Fn(method) => Some(method.sig.ident.to_string()),
                _ => None,
            });
            Some((app.path.segments.last()?.ident.to_string(), names.collect()))
        })
        .collect()
}

#[test]
fn a_page_passes_on_each_method_that_an_app_of_the_site_has() {
    let calls = Rc::new(RefCell::new(BTreeSet::new()));
    let mut runtime = Runtime::new(Page::new(Recorder(calls.clone()))).unwrap();
    runtime.render_extended(300., 200., &mut Fonts).unwrap();
    runtime.wake().unwrap();
    runtime.render_extended(300., 200., &mut Fonts).unwrap();
    let _ = runtime.dispatch(Event::FocusNext { reverse: false });
    let _ = runtime.dispatch(Event::Activate);
    let calls: BTreeSet<String> = calls.borrow().iter().map(|&name| name.to_owned()).collect();

    let apps: Vec<_> = [methods("src/scene.rs"), methods("src/home.rs")].concat();
    let names: Vec<&str> = apps.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["Page", "StoryApp", "HomeApp"]);
    let page = &apps[0].1;
    for (name, methods) in &apps[1..] {
        let lost: Vec<_> = methods.difference(page).collect();
        assert!(lost.is_empty(), "Page does not pass on {lost:?} of {name}");
    }
    // Each method of `Page` reaches the app in it.
    assert_eq!(&calls, page);
}

#[test]
fn a_page_draws_what_its_app_draws() {
    fn draw<A: Application>(app: A) -> String {
        let mut runtime = Runtime::new(app).unwrap();
        runtime.set_reduced_motion(true);
        let first = runtime.render_extended(460., 440., &mut Fonts).unwrap();
        // The controls of the page arrive with a wake.
        runtime.wake().unwrap();
        let second = runtime.render_extended(460., 440., &mut Fonts).unwrap();
        assert!(!first.ops().is_empty());
        format!("{:?}\n{:?}", first.ops(), second.ops())
    }
    fn same<S: Scene<Message = Message>>() {
        let story = S::STORY;
        for selection in Selection::all(story).into_iter().step_by(7) {
            let app = || {
                scene::set_selection(selection.clone(), true);
                StoryApp::<S>::default()
            };
            let alone = draw(app());
            assert_eq!(
                draw(Page::new(app())),
                alone,
                "{}: {selection:?}",
                story.family
            );
        }
    }
    draw(Page::new(HomeApp));
    assert_eq!(each_scene!(same), stories::ALL.len(), "a family is missing");
}
