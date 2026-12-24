//! The one app type and the one message type of the pages (issue 599).

use std::any::TypeId;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use surface::{Node, Role, Style, TextMeasurer};
use surface_app::{
    AnimationFrame, AnimationUpdate, Application, Event, FrameInput, FramePress,
    InputAnimationUpdate, Queue, Runtime, View,
};
use surface_docs_site::{
    each_scene,
    home::HomeApp,
    scene::{self, Message, Page, Scene, StoryApp},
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
    each_scene!(same);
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

/// All `.rs` files of a folder.
fn sources(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(sources(&path));
        } else if path.extension().is_some_and(|end| end == "rs") {
            files.push(path);
        }
    }
    files
}

/// The methods in the `impl Application for` blocks of one file, by app.
fn methods(path: &Path) -> Vec<(String, BTreeSet<String>)> {
    let text = std::fs::read_to_string(path).unwrap();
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

    let site = Path::new(env!("CARGO_MANIFEST_DIR"));
    let apps: BTreeMap<_, _> = ["src", "stories"]
        .iter()
        .flat_map(|dir| sources(&site.join(dir)))
        .flat_map(|file| methods(&file))
        .collect();
    for name in ["HomeApp", "Page", "StoryApp"] {
        assert!(apps.contains_key(name), "no {name}");
    }
    let page = &apps["Page"];
    for (name, methods) in &apps {
        let lost: Vec<_> = methods.difference(page).collect();
        assert!(lost.is_empty(), "Page does not pass on {lost:?} of {name}");
    }
    // Each method of `Page` reaches the app in it.
    assert_eq!(&calls, page);
}

/// An app that answers with what it got.
struct Echo;

impl Application for Echo {
    type Message = Message;

    fn update(&mut self, _: Message) {}

    fn animation_frame_with_press_detail(
        &mut self,
        _: AnimationFrame<'_>,
        input: FrameInput<'_>,
        pressed: Option<&str>,
        _: Option<FramePress<'_>>,
        hovered: Option<&str>,
    ) -> InputAnimationUpdate {
        InputAnimationUpdate {
            animation: AnimationUpdate {
                rebuild: pressed == Some("pressed"),
                request_next: hovered == Some("hovered"),
            },
            suppress_touch_activation: input.focused == Some("focused"),
        }
    }

    fn view(&self) -> View<Message> {
        HomeApp.view()
    }
}

#[test]
fn a_page_keeps_the_values_of_a_frame_and_the_answer_in_their_places() {
    let runtime = Runtime::new(HomeApp).unwrap();
    let ask = |pressed, hovered, focused| {
        let frame = AnimationFrame {
            now_ms: None,
            reduced_motion: false,
            dom: runtime.dom(),
            layout: None,
        };
        let input = FrameInput {
            pointer: None,
            focused,
            touch: None,
            touch_cancelled: false,
        };
        let answer =
            Page::new(Echo).animation_frame_with_press_detail(frame, input, pressed, None, hovered);
        [
            answer.animation.rebuild,
            answer.animation.request_next,
            answer.suppress_touch_activation,
        ]
    };
    assert_eq!(ask(Some("pressed"), None, None), [true, false, false]);
    assert_eq!(ask(None, Some("hovered"), None), [false, true, false]);
    assert_eq!(ask(None, None, Some("focused")), [false, false, true]);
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
    assert_eq!(draw(Page::new(HomeApp)), draw(HomeApp));
    each_scene!(same);
}
