//! The canvas preview of the Checkbox story (issue 489).

use surface::{ExtendedDisplayList, TextMeasurer};
use surface_app::{Event, Runtime};
use surface_docs_site::{
    demos::checkbox::{layout, CheckboxScene},
    scene::StoryApp,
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

const IDS: [&str; 3] = ["terms", "state-enabled", "state-disabled"];

fn run(
    selection: Selection,
    width: f32,
) -> (Runtime<StoryApp<CheckboxScene>>, ExtendedDisplayList) {
    let size = layout(&selection, width);
    let app = StoryApp::<CheckboxScene>::new(selection, size.stacked);
    let mut runtime = Runtime::new(app).unwrap();
    runtime.set_reduced_motion(true);
    let list = runtime
        .render_extended(width, size.height, &mut Fonts)
        .unwrap();
    (runtime, list)
}

fn selection(values: [usize; 4], density: usize, dark: bool) -> Selection {
    Selection {
        values: values.to_vec(),
        density,
        dark,
    }
}

#[test]
fn each_control_of_the_canvas_form_changes_the_canvas() {
    let base = selection([0; 4], 0, false);
    assert_eq!(Selection::of(&stories::checkbox::STORY), base);
    let before = format!("{:?}", run(base, 460.).1.ops());
    for changed in [
        selection([1, 0, 0, 0], 0, false),
        selection([2, 0, 0, 0], 0, false),
        selection([0, 1, 0, 0], 0, false),
        selection([0, 0, 0, 1], 0, false),
        selection([0; 4], 0, true),
    ] {
        let after = format!("{:?}", run(changed.clone(), 460.).1.ops());
        assert_ne!(after, before, "{changed:?}");
    }
}

/// Density lowers the face of a checkbox, but the canvas keeps the 48 dp
/// touch target, so a canvas at density -3 paints the same.
#[test]
fn the_three_canvas_checkboxes_fit_their_canvas() {
    for density in 0..4 {
        for width in [300., 460., 640.] {
            let selection = selection([2, 1, 0, 0], density, false);
            let height = layout(&selection, width).height;
            let (runtime, _) = run(selection, width);
            for id in IDS {
                let node = runtime.dom().by_id(id).unwrap_or_else(|| panic!("no {id}"));
                let b = runtime.computed().unwrap().nodes[node.index()].bounds;
                assert!(
                    b.x >= 0. && b.y >= 0. && b.x + b.width <= width && b.y + b.height <= height,
                    "{density} {id} at {width}: {b:?} in {height}"
                );
            }
        }
    }
}

#[test]
fn keyboard_reaches_and_toggles_the_live_checkbox_only() {
    let (mut runtime, first) = run(selection([0; 4], 0, false), 460.);
    for _ in 0..3 {
        runtime
            .dispatch(Event::FocusNext { reverse: false })
            .unwrap();
        assert_eq!(runtime.focused(), Some("terms"));
    }
    runtime.dispatch(Event::Activate).unwrap();
    let height = layout(&selection([0; 4], 0, false), 460.).height;
    let after = runtime.render_extended(460., height, &mut Fonts).unwrap();
    assert_ne!(format!("{:?}", after.ops()), format!("{:?}", first.ops()));
}
