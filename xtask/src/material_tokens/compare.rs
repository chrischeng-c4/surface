//! Compares the rows of the map with Google's tokens.

use anyhow::{bail, Result};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write;

use super::map::Row;
use super::parse::{Tokens, Value};

/// One entry of `docs/material-token-differences.json`.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub constant: String,
    pub token: String,
    /// Our value and Google's, as the command prints them.
    pub surface: String,
    pub google: String,
    pub reason: String,
    /// A file, with an anchor if needed, or `#` and the number of an issue.
    pub place: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Equal,
    Different,
    /// The list has it, with this reason and place.
    Intended(String),
    /// Google has no such token.
    Gone,
}

#[derive(Clone, Debug)]
pub struct Difference {
    pub family: &'static str,
    pub ours: &'static str,
    pub token: &'static str,
    pub surface: String,
    pub google: String,
    pub outcome: Outcome,
}

/// A value of Google that no constant of ours stands for.
#[derive(Clone, Debug)]
pub struct Missing {
    pub family: String,
    pub token: String,
    pub google: String,
}

#[derive(Debug, Default)]
pub struct Report {
    pub rows: Vec<Difference>,
    pub missing: Vec<Missing>,
    pub stale: Vec<String>,
    /// Color roles and elevation levels, which are not compared.
    pub colors: usize,
    pub elevations: usize,
}

/// Files that the component files refer to. Their own values are no components.
const BASE: [&str; 9] = [
    "ColorDark",
    "ColorLight",
    "ColorSchemeKey",
    "Elevation",
    "Measurement",
    "MotionSchemeKey",
    "Palette",
    "ShapeKey",
    "TypographyKey",
];

pub fn compare(tokens: &Tokens, rows: &[Row], list: &[Entry]) -> Result<Report> {
    let mut report = Report::default();
    let mut used = HashSet::new();
    for row in rows {
        let surface = row.value.to_string();
        let (google, outcome) = if tokens.get(row.token).is_none() {
            (String::new(), Outcome::Gone)
        } else {
            let value = tokens.value(row.token)?;
            if !value.is_compared() {
                bail!("{}: cannot compare `{value}`", row.token);
            }
            let google = value.to_string();
            let entry = list.iter().position(|e| {
                e.constant == row.ours
                    && e.token == row.token
                    && e.surface == surface
                    && e.google == google
            });
            let outcome = if value.same(&row.value) {
                Outcome::Equal
            } else if let Some(i) = entry {
                used.insert(i);
                Outcome::Intended(format!("{} ({})", list[i].reason, list[i].place))
            } else {
                Outcome::Different
            };
            (google, outcome)
        };
        report.rows.push(Difference {
            family: row.family,
            ours: row.ours,
            token: row.token,
            surface,
            google,
            outcome,
        });
    }
    report.stale = list
        .iter()
        .enumerate()
        .filter(|(i, _)| !used.contains(i))
        .map(|(_, e)| format!("{} {}, {} {}", e.constant, e.surface, e.token, e.google))
        .collect();

    let covered: HashSet<&str> = rows.iter().map(|row| row.token).collect();
    // A file belongs to the family that uses it most.
    let mut uses: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for row in rows {
        *uses.entry((object(row.token), row.family)).or_default() += 1;
    }
    let mut families: HashMap<&str, (&str, usize)> = HashMap::new();
    for ((object, family), count) in uses {
        let most = families.entry(object).or_insert((family, count));
        if count > most.1 {
            *most = (family, count);
        }
    }
    for token in tokens.names() {
        let object = object(token);
        if BASE.contains(&object)
            || object == "Shape"
            || object == "Typeface"
            || covered.contains(token)
        {
            continue;
        }
        let value = tokens.value(token)?;
        match value {
            Value::Color(_) => report.colors += 1,
            Value::Elevation(_) => report.elevations += 1,
            value if value.is_compared() => report.missing.push(Missing {
                family: families.get(object).map_or_else(
                    || format!("not in the map: {object}"),
                    |(family, _)| (*family).to_owned(),
                ),
                token: token.to_owned(),
                google: value.to_string(),
            }),
            _ => {}
        }
    }
    Ok(report)
}

/// Each pair that differs counts, with or without a reason in the list.
fn differences<'a>(outcomes: impl Iterator<Item = &'a Outcome>) -> String {
    let (mut intended, mut other) = (0, 0);
    for outcome in outcomes {
        match outcome {
            Outcome::Intended(_) => intended += 1,
            Outcome::Different | Outcome::Gone => other += 1,
            Outcome::Equal => {}
        }
    }
    format!(
        "different {} (intended {intended}, not in the list {other})",
        intended + other
    )
}

fn object(token: &str) -> &str {
    token.split('.').next().unwrap_or(token)
}

impl Report {
    pub fn failed(&self) -> bool {
        !self.stale.is_empty()
            || self
                .rows
                .iter()
                .any(|row| matches!(row.outcome, Outcome::Different | Outcome::Gone))
    }

    pub fn count(&self, is: impl Fn(&Outcome) -> bool) -> usize {
        self.rows.iter().filter(|row| is(&row.outcome)).count()
    }

    /// `all` also lists the equal and the missing values.
    pub fn text(&self, all: bool) -> String {
        let mut families: BTreeMap<&str, (Vec<&Difference>, Vec<&Missing>)> = BTreeMap::new();
        for row in &self.rows {
            families.entry(row.family).or_default().0.push(row);
        }
        for value in &self.missing {
            families.entry(&value.family).or_default().1.push(value);
        }
        let mut out = String::new();
        let mut line = |text: String| {
            let _ = writeln!(out, "{text}");
        };
        for (family, (rows, missing)) in &families {
            let count = |is: fn(&Outcome) -> bool| rows.iter().filter(|r| is(&r.outcome)).count();
            if rows.is_empty() {
                line(format!("{family:<34} missing {}", missing.len()));
            } else {
                line(format!(
                    "{family:<34} equal {}  {}  missing {}",
                    count(|o| *o == Outcome::Equal),
                    differences(rows.iter().map(|row| &row.outcome)),
                    missing.len(),
                ));
            }
            for row in rows {
                let both = format!(
                    "{} = {}, {} = {}",
                    row.ours, row.surface, row.token, row.google
                );
                match &row.outcome {
                    Outcome::Equal if all => line(format!("  equal      {both}")),
                    Outcome::Equal => {}
                    Outcome::Different => line(format!("  different  {both}")),
                    Outcome::Intended(why) => line(format!("  intended   {both}: {why}")),
                    Outcome::Gone => line(format!(
                        "  different  {} = {}, Google has no {}",
                        row.ours, row.surface, row.token
                    )),
                }
            }
            if all {
                for value in missing {
                    line(format!("  missing    {} = {}", value.token, value.google));
                }
            }
        }
        for entry in &self.stale {
            line(format!("no longer applies: {entry}"));
        }
        line(format!(
            "total: equal {}, {}, missing {}; not compared: {} color roles, {} elevations",
            self.count(|o| *o == Outcome::Equal),
            differences(self.rows.iter().map(|row| &row.outcome)),
            self.missing.len(),
            self.colors,
            self.elevations,
        ));
        out
    }
}
