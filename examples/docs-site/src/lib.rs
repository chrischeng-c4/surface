//! The Surface docs site (issues 474 and 489).

#[cfg(not(target_arch = "wasm32"))]
pub mod coverage;
pub mod demos;
pub mod families;
pub mod fonts;
pub mod home;
#[cfg(not(target_arch = "wasm32"))]
pub mod markup;
pub mod meta;
#[cfg(not(target_arch = "wasm32"))]
pub mod pages;
pub mod scene;
pub use surface_docs_stories::{stories, story};
pub mod template;
#[cfg(target_arch = "wasm32")]
mod web;
