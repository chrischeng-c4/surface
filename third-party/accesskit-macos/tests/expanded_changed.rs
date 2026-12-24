// Copyright 2022 The AccessKit Authors. All rights reserved.
// Licensed under the Apache License, Version 2.0 (found in
// the LICENSE-APACHE file) or the MIT license (found in
// the LICENSE-MIT file), at your option.

//! The adapter posts one `AXExpandedChanged` for each change of an expanded
//! state. This binary defines `NSAccessibilityPostNotification` itself, so
//! the linker takes it before the one of AppKit and the test reads each post.
//! Nothing reaches macOS, so this does not show what VoiceOver says.

use std::cell::RefCell;

use accesskit::{
    ActionHandler, ActionRequest, ActivationHandler, HasPopup, Node, NodeId, Role, TreeId,
    TreeInfo, TreeUpdate,
};
use accesskit_macos::Adapter;
use objc2::{
    msg_send,
    rc::{Id, autoreleasepool},
    runtime::AnyObject,
    sel,
};
use objc2_app_kit::NSView;
use objc2_foundation::{MainThreadMarker, NSArray, NSObject, NSString};

/// The element, the notification, and what the element answers for
/// `isAccessibilityExpanded` at that moment.
type Post = (*const AnyObject, String, bool);

thread_local! {
    static POSTS: RefCell<Vec<Post>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
extern "C" fn NSAccessibilityPostNotification(element: &AnyObject, notification: &NSString) {
    let expanded: bool = unsafe { msg_send![element, isAccessibilityExpanded] };
    POSTS.with_borrow_mut(|posts| posts.push((element, notification.to_string(), expanded)));
}

const ROOT: NodeId = NodeId(0);
const ITEM: NodeId = NodeId(1);

#[derive(Clone, Copy)]
struct Item {
    role: Role,
    popup: Option<HasPopup>,
    expanded: Option<bool>,
    label: &'static str,
    hidden: bool,
}

impl Item {
    fn update(self) -> TreeUpdate {
        let mut root = Node::new(Role::Window);
        root.set_children([ITEM]);
        let mut item = Node::new(self.role);
        item.set_label(self.label);
        if let Some(popup) = self.popup {
            item.set_has_popup(popup);
        }
        if let Some(expanded) = self.expanded {
            item.set_expanded(expanded);
        }
        if self.hidden {
            item.set_hidden();
        }
        TreeUpdate {
            nodes: vec![(ROOT, root), (ITEM, item)],
            tree: Some(TreeInfo::new(ROOT)),
            tree_id: TreeId::ROOT,
            focus: ROOT,
        }
    }
}

impl ActivationHandler for Item {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        Some(self.update())
    }
}

struct NoActions;

impl ActionHandler for NoActions {
    fn do_action(&mut self, _request: ActionRequest) {
        panic!("reading attributes must not send an action");
    }
}

/// Apply one update. Return its posts of `AXExpandedChanged` and the names
/// of all its posts.
fn apply(adapter: &mut Adapter, item: Item) -> (Vec<Post>, Vec<String>) {
    if let Some(events) = adapter.update_if_active(|| item.update()) {
        events.raise();
    }
    let posts = POSTS.take();
    let names = posts.iter().map(|(_, name, _)| name.clone()).collect();
    let expanded = posts
        .into_iter()
        .filter(|(_, name, _)| name == "AXExpandedChanged")
        .collect();
    (expanded, names)
}

fn check(view: &NSView, role: Role, popup: Option<HasPopup>) {
    let mut item = Item {
        role,
        popup,
        expanded: Some(false),
        label: "Quiet, 44 tabs",
        hidden: false,
    };
    // The detached view lives through the adapter and all its AppKit queries.
    let mut adapter =
        unsafe { Adapter::new((view as *const NSView).cast_mut().cast(), false, NoActions) };
    let children = adapter.view_children(&mut item);
    // The adapter returns an autoreleased array which remains valid inside main's pool.
    let element: *const NSObject = unsafe { children.as_ref() }.unwrap().first().unwrap();
    let children: Id<NSArray<NSObject>> =
        unsafe { objc2::msg_send_id![element, accessibilityChildren] };
    let element: &NSObject = children.first().unwrap();
    let state = || -> (bool, bool) {
        unsafe {
            (
                msg_send![element, isAccessibilitySelectorAllowed: sel!(isAccessibilityExpanded)],
                msg_send![element, isAccessibilityExpanded],
            )
        }
    };
    assert_eq!(state(), (true, false), "{role:?}");
    assert_eq!(POSTS.take(), [], "{role:?}: the first tree posts nothing");

    let target: *const AnyObject = (element as *const NSObject).cast();
    for (expanded, changed) in [
        (Some(false), false),
        (Some(true), true),
        (Some(true), false),
        (Some(false), true),
        (Some(false), false),
        // An added or a removed state is a change too.
        (None, true),
        (None, false),
        (Some(true), true),
    ] {
        item.expanded = expanded;
        let (posts, names) = apply(&mut adapter, item);
        let value = expanded.unwrap_or(false);
        let expected: Vec<Post> = changed
            .then(|| (target, "AXExpandedChanged".to_owned(), value))
            .into_iter()
            .collect();
        assert_eq!(posts, expected, "{role:?}, {expanded:?}");
        assert_eq!(
            names.len(),
            posts.len(),
            "{role:?}, {expanded:?}: {names:?}"
        );
        assert_eq!(state(), (expanded.is_some(), value), "{role:?}");
    }

    // Another change of the node is no change of the state.
    item.label = "Quiet, 45 tabs";
    let (posts, names) = apply(&mut adapter, item);
    assert_eq!(posts, [], "{role:?}");
    assert!(!names.is_empty(), "{role:?}: the new label is posted");

    // A node that appears with a state posts nothing for it.
    item.hidden = true;
    assert_eq!(apply(&mut adapter, item).0, [], "{role:?}");
    item.hidden = false;
    item.expanded = Some(false);
    assert_eq!(apply(&mut adapter, item).0, [], "{role:?}");
}

fn main() {
    autoreleasepool(|_| {
        let mtm = MainThreadMarker::new().expect("run on the AppKit main thread");
        let view = unsafe { NSView::new(mtm) };
        for (role, popup) in [
            (Role::Button, None),
            (Role::Button, Some(HasPopup::Menu)),
            (Role::MenuItem, None),
            (Role::MenuItem, Some(HasPopup::Menu)),
            (Role::ComboBox, Some(HasPopup::Listbox)),
        ] {
            check(&view, role, popup);
            // The dropped adapter posts that its elements are gone.
            POSTS.take();
        }
    });
}
