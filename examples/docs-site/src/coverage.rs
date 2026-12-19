//! The parts of `docs/material-coverage.json` that the site shows.

use std::collections::BTreeMap;

use serde::Deserialize;

/// The file as it is in the repository.
pub const JSON: &str = include_str!("../../../docs/material-coverage.json");

#[derive(Deserialize)]
pub struct Coverage {
    pub inspected: String,
    /// Status word to its meaning.
    pub statuses: BTreeMap<String, String>,
    pub not_run: Vec<String>,
    pub families: Vec<Record>,
}

#[derive(Deserialize)]
pub struct Record {
    pub id: String,
    /// Google's page for the family.
    pub spec: String,
    pub tracks: Tracks,
}

#[derive(Deserialize)]
pub struct Tracks {
    pub canvas_native: Track,
    pub canvas_web: Track,
    pub html: Track,
}

#[derive(Deserialize)]
pub struct Track {
    pub status: String,
}

impl Record {
    /// Label and status of the three tracks, in the order the site shows.
    pub fn statuses(&self) -> [(&'static str, &str); 3] {
        [
            ("Canvas, native", &self.tracks.canvas_native.status),
            ("Canvas, web", &self.tracks.canvas_web.status),
            ("HTML", &self.tracks.html.status),
        ]
    }
}

impl Coverage {
    pub fn parse(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|error| format!("material-coverage.json: {error}"))
    }
}
