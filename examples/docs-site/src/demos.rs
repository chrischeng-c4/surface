//! The demos: what each story folder adds in `preview.rs`. The build script
//! finds the folders.

use crate::scene::Layout;
use crate::template::Selection;

include!(concat!(env!("OUT_DIR"), "/demos.rs"));
