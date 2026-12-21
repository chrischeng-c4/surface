//! `--shard`: the parts of the suite that CI runs on separate runners
//! (issue #558).
//!
//! The `material` suite is split by module (see `material::CASES`). Each of
//! the other suites runs whole, in one shard.

use anyhow::{bail, Result};

/// The number of shards. `.github/workflows/ci.yml` has the same list.
pub const SHARDS: u8 = 6;

/// The shard that runs each suite but `material`. A new suite goes to it.
const OTHER_SUITES: u8 = 1;

/// Parse the value of `--shard`.
pub fn parse(value: &str) -> Result<u8> {
    match value.parse() {
        Ok(shard) if (1..=SHARDS).contains(&shard) => Ok(shard),
        _ => bail!("unknown shard `{value}`: the shards are 1 to {SHARDS}"),
    }
}

/// The suites of `selected` that `shard` runs, in the given order. Without a
/// shard, all of them.
pub fn suites(selected: &[String], shard: Option<u8>) -> Vec<String> {
    match shard {
        None => selected.to_vec(),
        Some(shard) => selected
            .iter()
            .filter(|suite| *suite == "material" || shard == OTHER_SUITES)
            .cloned()
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{material, SUITES};
    use std::path::Path;

    fn all_suites() -> Vec<String> {
        SUITES.iter().map(|s| s.to_string()).collect()
    }

    fn read(path: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    #[test]
    fn a_shard_is_a_number_from_one_to_the_count() {
        for shard in 1..=SHARDS {
            assert_eq!(parse(&shard.to_string()).unwrap(), shard);
        }
        for bad in ["0", &(SHARDS + 1).to_string(), "-1", "", "all", "1/6"] {
            let error = parse(bad).expect_err(bad).to_string();
            assert!(error.contains("unknown shard"), "{bad}: {error}");
        }
    }

    #[test]
    fn no_shard_runs_everything_in_order() {
        assert_eq!(suites(&all_suites(), None), all_suites());
        assert_eq!(material::steps(None), material::STEPS.to_vec());
    }

    #[test]
    fn each_suite_but_material_runs_in_exactly_one_shard() {
        for suite in SUITES {
            let shards = (1..=SHARDS)
                .filter(|&k| suites(&all_suites(), Some(k)).iter().any(|s| s == suite))
                .count();
            let expected = if suite == "material" {
                usize::from(SHARDS)
            } else {
                1
            };
            assert_eq!(shards, expected, "{suite}");
        }
    }

    #[test]
    fn the_shards_together_are_the_whole_material_suite() {
        let mut sharded = Vec::new();
        for shard in 1..=SHARDS {
            let steps = material::steps(Some(shard));
            assert!(!steps.is_empty(), "shard {shard} has no material step");
            sharded.extend(steps);
        }
        let mut whole = material::steps(None);
        sharded.sort_unstable();
        whole.sort_unstable();
        assert_eq!(sharded, whole, "a step is in no shard or in two");
        let count = whole.len();
        whole.dedup();
        assert_eq!(whole.len(), count, "a step is listed twice");
    }

    /// A new module or step that is not in the list runs in no shard.
    #[test]
    fn each_step_of_each_material_file_is_listed() {
        let listed = material::steps(None);
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for entry in std::fs::read_dir(src).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            if !name.starts_with("material") {
                continue;
            }
            let text = read(&format!("src/{name}"));
            for (index, part) in text.split('"').enumerate() {
                let is_step = part.len() > 1
                    && part.starts_with('M')
                    && part[1..].bytes().all(|b| b.is_ascii_digit());
                // M23 is the failure dump: only a failed run reaches it.
                if index > 0 && is_step && part != "M23" {
                    assert!(listed.contains(&part), "{name}: {part} is in no shard");
                }
            }
        }
    }

    #[test]
    fn the_workflow_runs_each_shard() {
        let workflow = read("../.github/workflows/ci.yml");
        let list: Vec<String> = (1..=SHARDS).map(|k| k.to_string()).collect();
        let line = format!("shard: [{}]", list.join(", "));
        assert!(workflow.contains(&line), "ci.yml needs `{line}`");
        let name = format!("name: e2e shard ${{{{ matrix.shard }}}} of {SHARDS}\n");
        assert!(
            workflow.contains(&name),
            "ci.yml needs `{}`",
            name.trim_end()
        );
    }
}
