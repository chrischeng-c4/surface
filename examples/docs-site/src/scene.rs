//! The canvas app of a component page. On top is the live component, which
//! follows every control. Below it are an enabled and a disabled one, unless
//! the story has neither. A story gives the parts as a [`Scene`].

use std::{any::Any, cell::RefCell, rc::Rc};

use surface::{Align, Length, Node, Role, Style};
use surface_app::{
    AnimationFrame, AnimationUpdate, Application, FrameInput, FramePress, InputAnimationUpdate,
    Queue, View,
};
use surface_material::{Density, Theme};

use crate::story::Story;
use crate::template::Selection;

/// Padding of the canvas, and the gap between its parts.
pub const GAP: f32 = 16.;
/// Height of the "Enabled" and "Disabled" captions.
pub const CAPTION: f32 = 20.;

/// How the canvas preview lays out in a canvas of one width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub height: f32,
    pub stacked: bool,
}

impl Layout {
    /// The canvas is as high as its content. `live` is the height of the live
    /// component, and `wide` the width of one.
    pub fn of(live: f32, wide: f32, width: f32) -> Self {
        // Room to spare, because the estimate is not the font of the host.
        let stacked = width < 2. * wide + 3. * GAP;
        let fixed = CAPTION + live;
        let row = if stacked { 2. * fixed + GAP } else { fixed };
        Self {
            height: GAP + live + GAP + 1. + GAP + row + GAP,
            stacked,
        }
    }
}

/// The density and theme that the two template controls choose.
pub fn theme(selection: &Selection) -> Theme {
    let theme = if selection.dark {
        Theme::dark()
    } else {
        Theme::light()
    };
    theme.with_density(density(selection))
}

pub fn density(selection: &Selection) -> Density {
    [
        Density::Standard,
        Density::Comfortable,
        Density::Compact,
        Density::Dense,
    ][selection.density]
}

/// A message of any page. All pages have this one message type, so that the
/// runtime, the window host and the components are compiled once, not once for
/// each page (issue 599).
#[derive(Clone)]
pub struct Message(Rc<dyn Any>);

impl Message {
    pub fn new<T: 'static>(value: T) -> Self {
        Self(Rc::new(value))
    }

    /// The value, or `None` when the message holds another type.
    pub fn get<T: Clone + 'static>(&self) -> Option<T> {
        self.0.downcast_ref().cloned()
    }
}

/// The one app type that the browser mounts, with the app of a page in it. It
/// passes on each method that an app of this site has.
pub struct Page(Box<dyn Application<Message = Message>>);

impl Page {
    pub fn new(app: impl Application<Message = Message>) -> Self {
        Self(Box::new(app))
    }
}

impl Application for Page {
    type Message = Message;

    fn update(&mut self, message: Message) {
        self.0.update(message);
    }

    fn attach_queue(&mut self, queue: Queue<Message>) {
        self.0.attach_queue(queue);
    }

    fn viewport_changed(&mut self, width: f32, height: f32) -> bool {
        self.0.viewport_changed(width, height)
    }

    fn wake(&mut self) {
        self.0.wake();
    }

    fn observes_frame_input(&self) -> bool {
        self.0.observes_frame_input()
    }

    fn animation_frame_with_press_detail(
        &mut self,
        frame: AnimationFrame<'_>,
        input: FrameInput<'_>,
        pressed: Option<&str>,
        press: Option<FramePress<'_>>,
        hovered: Option<&str>,
    ) -> InputAnimationUpdate {
        self.0
            .animation_frame_with_press_detail(frame, input, pressed, press, hovered)
    }

    fn view(&self) -> View<Message> {
        self.0.view()
    }
}

pub trait Scene: Default + 'static {
    type Message: Clone + 'static;
    const STORY: &'static Story;
    /// The captions of the pair: the first fixed component, then the second.
    const CAPTIONS: [&'static str; 2] = ["Enabled", "Disabled"];

    /// New controls. Reset state that a control sets.
    fn select(&mut self, _selection: &Selection) {}
    fn update(&mut self, _message: Self::Message) {}
    /// The runtime queue, for motion that posts messages of its own.
    fn attach_queue(&mut self, _queue: Queue<Self::Message>) {}
    /// The size of the canvas, such as for an overlay inside it. Return true
    /// when the view must be built again.
    fn resize(&mut self, _width: f32, _height: f32) -> bool {
        false
    }
    /// The live component, made by the compiled sample.
    fn live(&self, selection: &Selection) -> View<Self::Message>;
    /// The same component with another `id`, enabled or disabled. The
    /// template takes its input away.
    fn fixed(&self, selection: &Selection, id: &str, disabled: bool)
        -> Option<View<Self::Message>>;
    fn advance(
        &mut self,
        _selection: &Selection,
        _frame: AnimationFrame<'_>,
        _input: FrameInput<'_>,
        _press: Option<FramePress<'_>>,
        _hovered: Option<&str>,
    ) -> AnimationUpdate {
        AnimationUpdate::default()
    }
}

thread_local! {
    /// Controls set from outside the app, taken on the next wake.
    static NEXT: RefCell<Option<(Selection, bool)>> = const { RefCell::new(None) };
}

/// Hands new controls to the preview. Wake the host after this.
pub fn set_selection(selection: Selection, stacked: bool) {
    NEXT.with(|next| *next.borrow_mut() = Some((selection, stacked)));
}

pub struct StoryApp<S> {
    pub scene: S,
    pub selection: Selection,
    /// The two fixed components are one above the other.
    pub stacked: bool,
}

impl<S: Scene> StoryApp<S> {
    pub fn new(selection: Selection, stacked: bool) -> Self {
        let mut scene = S::default();
        scene.select(&selection);
        Self {
            scene,
            selection,
            stacked,
        }
    }
}

impl<S: Scene> Default for StoryApp<S> {
    fn default() -> Self {
        Self::new(Selection::of(S::STORY), false)
    }
}

/// An enabled or disabled component below its caption.
fn captioned<M>(theme: &Theme, caption: &str, component: View<M>) -> View<M> {
    let caption = Node::new(Role::Text, caption)
        .text(caption)
        .styled(Style::column().foreground(theme.colors.on_surface_variant));
    View::new(
        Node::new(Role::Group, "State")
            .styled(Style::column().align(Align::Center).gap(4.).shrink(0.)),
    )
    .children([View::new(caption), component])
}

/// A full-size surface with its content in the middle.
pub fn stage<M>(theme: &Theme, name: &str, row: bool, children: Vec<View<M>>) -> View<M> {
    let style = if row { Style::row() } else { Style::column() };
    View::new(
        Node::new(Role::Window, name).id("stage").styled(
            style
                .width(Length::Percent(1.))
                .height(Length::Percent(1.))
                .align(Align::Center)
                .justify(Align::Center)
                .gap(GAP)
                .wrap(row)
                .background(theme.colors.surface)
                .foreground(theme.colors.on_surface),
        ),
    )
    .children(children)
}

impl<S: Scene> Application for StoryApp<S> {
    type Message = S::Message;

    fn update(&mut self, message: S::Message) {
        self.scene.update(message);
    }

    fn attach_queue(&mut self, queue: Queue<S::Message>) {
        self.scene.attach_queue(queue);
    }

    fn viewport_changed(&mut self, width: f32, height: f32) -> bool {
        self.scene.resize(width, height)
    }

    fn wake(&mut self) {
        if let Some((selection, stacked)) = NEXT.with(|next| next.borrow_mut().take()) {
            self.scene.select(&selection);
            (self.selection, self.stacked) = (selection, stacked);
        }
    }

    fn observes_frame_input(&self) -> bool {
        true
    }

    fn animation_frame_with_press_detail(
        &mut self,
        frame: AnimationFrame<'_>,
        input: FrameInput<'_>,
        _pressed: Option<&str>,
        press: Option<FramePress<'_>>,
        hovered: Option<&str>,
    ) -> InputAnimationUpdate {
        InputAnimationUpdate {
            animation: self
                .scene
                .advance(&self.selection, frame, input, press, hovered),
            suppress_touch_activation: false,
        }
    }

    fn view(&self) -> View<S::Message> {
        let theme = theme(&self.selection);
        let fixed: Vec<_> = [false, true]
            .into_iter()
            .filter_map(|disabled| {
                let id = ["state-enabled", "state-disabled"][usize::from(disabled)];
                let component = self.scene.fixed(&self.selection, id, disabled)?;
                Some(captioned(
                    &theme,
                    S::CAPTIONS[usize::from(disabled)],
                    component.without_interaction(None),
                ))
            })
            .collect();
        let mut parts = vec![self.scene.live(&self.selection)];
        if !fixed.is_empty() {
            let line = Node::new(Role::Group, "Divider").styled(
                Style::row()
                    .width(Length::Percent(0.9))
                    .height(Length::Px(1.))
                    .shrink(0.)
                    .background(theme.colors.outline_variant),
            );
            let row = if self.stacked {
                Style::column()
            } else {
                Style::row()
            };
            let row = Node::new(Role::Group, "Fixed states")
                .styled(row.align(Align::Center).gap(GAP).shrink(0.));
            parts.extend([View::new(line), View::new(row).children(fixed)]);
        }
        stage(&theme, "Component preview", false, parts)
    }
}
