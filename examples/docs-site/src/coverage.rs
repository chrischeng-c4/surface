//! The parts of `docs/material-coverage.json` that the site shows.

/// The file as it is in the repository.
pub const JSON: &str = include_str!("../../../docs/material-coverage.json");

pub struct Coverage {}

impl Coverage {
    pub fn parse(_text: &str) -> Result<Self, String> {
        Ok(Self {})
    }
}
