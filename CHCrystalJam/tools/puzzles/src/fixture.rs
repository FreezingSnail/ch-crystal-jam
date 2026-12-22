//! Language-neutral fixture parsing for reference excavations.
//!
//! Fixtures are plain `key=value` text lines with a `rows=` line followed by
//! the board rows (one per line, last field in the file).

use std::fmt;

use crate::rules::{replay_route, Board, Mask, Replay, RulesError};

pub const FIXTURE_COUNT: usize = 9;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FixtureError {
    Message(String),
}

impl FixtureError {
    fn new(message: impl Into<String>) -> FixtureError {
        FixtureError::Message(message.into())
    }
}

impl fmt::Display for FixtureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FixtureError::Message(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for FixtureError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fixture {
    pub name: String,
    pub region: u8,
    pub level: u8,
    pub budget: u16,
    pub spent: u16,
    pub route: String,
    pub changed: Vec<u16>,
    pub crystal_count: u32,
    pub rows: Vec<String>,
    pub board: Board,
}

impl Fixture {
    pub fn changed_mask(&self) -> Mask {
        Mask::from_indices(&self.changed)
    }

    pub fn replay(&self, trace: bool) -> Result<Replay, RulesError> {
        replay_route(&self.board, self.budget, &self.route, trace)
    }
}

fn parse_u8(value: &str, key: &str) -> Result<u8, FixtureError> {
    value
        .parse::<u8>()
        .map_err(|_| FixtureError::new(format!("invalid {key} value {value:?}")))
}

fn parse_u16(value: &str, key: &str) -> Result<u16, FixtureError> {
    value
        .parse::<u16>()
        .map_err(|_| FixtureError::new(format!("invalid {key} value {value:?}")))
}

fn parse_u32(value: &str, key: &str) -> Result<u32, FixtureError> {
    value
        .parse::<u32>()
        .map_err(|_| FixtureError::new(format!("invalid {key} value {value:?}")))
}

pub fn parse_fixture(text: &str) -> Result<Fixture, FixtureError> {
    let lines: Vec<&str> = text
        .lines()
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();

    let mut name: Option<String> = None;
    let mut region: Option<u8> = None;
    let mut level: Option<u8> = None;
    let mut budget: Option<u16> = None;
    let mut spent: Option<u16> = None;
    let mut route: Option<String> = None;
    let mut changed_text: Option<String> = None;
    let mut crystal_count: Option<u32> = None;
    let mut rows: Option<Vec<String>> = None;

    let mut line_index = 0;
    while line_index < lines.len() {
        let line = lines[line_index];
        if rows.is_some() {
            if !line.is_empty() {
                rows.as_mut().unwrap().push(line.to_string());
            }
            line_index += 1;
            continue;
        }
        if line.trim().is_empty() {
            line_index += 1;
            continue;
        }
        let line_no = line_index + 1;
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| FixtureError::new(format!("expected key=value at line {line_no}")))?;
        let key = key.trim();
        let value = value.trim();
        match key {
            "name" => {
                if name.replace(value.to_string()).is_some() {
                    return Err(FixtureError::new(format!("duplicate key '{key}'")));
                }
            }
            "region" => {
                if region.replace(parse_u8(value, key)?).is_some() {
                    return Err(FixtureError::new(format!("duplicate key '{key}'")));
                }
            }
            "level" => {
                if level.replace(parse_u8(value, key)?).is_some() {
                    return Err(FixtureError::new(format!("duplicate key '{key}'")));
                }
            }
            "budget" => {
                if budget.replace(parse_u16(value, key)?).is_some() {
                    return Err(FixtureError::new(format!("duplicate key '{key}'")));
                }
            }
            "spent" => {
                if spent.replace(parse_u16(value, key)?).is_some() {
                    return Err(FixtureError::new(format!("duplicate key '{key}'")));
                }
            }
            "route" => {
                if route.replace(value.to_string()).is_some() {
                    return Err(FixtureError::new(format!("duplicate key '{key}'")));
                }
            }
            "changed" => {
                if changed_text.replace(value.to_string()).is_some() {
                    return Err(FixtureError::new(format!("duplicate key '{key}'")));
                }
            }
            "crystal_count" => {
                if crystal_count.replace(parse_u32(value, key)?).is_some() {
                    return Err(FixtureError::new(format!("duplicate key '{key}'")));
                }
            }
            "rows" => {
                if !value.is_empty() {
                    return Err(FixtureError::new(
                        "rows= must be followed by row lines, not an inline value",
                    ));
                }
                if rows.is_some() {
                    return Err(FixtureError::new("duplicate key 'rows'"));
                }
                rows = Some(Vec::new());
            }
            other => {
                return Err(FixtureError::new(format!(
                    "unknown fixture key {other:?} at line {line_no}"
                )));
            }
        }
        line_index += 1;
    }

    let name = name.ok_or_else(|| FixtureError::new("missing key 'name'"))?;
    let region = region.ok_or_else(|| FixtureError::new("missing key 'region'"))?;
    let level = level.ok_or_else(|| FixtureError::new("missing key 'level'"))?;
    let budget = budget.ok_or_else(|| FixtureError::new("missing key 'budget'"))?;
    let spent = spent.ok_or_else(|| FixtureError::new("missing key 'spent'"))?;
    let route = route.ok_or_else(|| FixtureError::new("missing key 'route'"))?;
    let changed_text = changed_text.ok_or_else(|| FixtureError::new("missing key 'changed'"))?;
    let crystal_count =
        crystal_count.ok_or_else(|| FixtureError::new("missing key 'crystal_count'"))?;
    let rows = rows.ok_or_else(|| FixtureError::new("missing key 'rows'"))?;
    if rows.is_empty() {
        return Err(FixtureError::new("rows= must be followed by board rows"));
    }

    let board = Board::parse(&rows.join("\n"))
        .map_err(|err| FixtureError::new(format!("invalid board in fixture: {err}")))?;

    let actual_crystals = board.crystal_count();
    if actual_crystals != crystal_count {
        return Err(FixtureError::new(format!(
            "crystal_count={crystal_count} does not match board count {actual_crystals}"
        )));
    }
    if spent > budget {
        return Err(FixtureError::new(format!(
            "spent={spent} exceeds budget={budget}"
        )));
    }

    let changed = if changed_text.trim().is_empty() {
        Vec::new()
    } else {
        let mut indices = Vec::new();
        for part in changed_text.split(',') {
            let index = part
                .trim()
                .parse::<u16>()
                .map_err(|_| FixtureError::new(format!("invalid changed index {part:?}")))?;
            if index >= board.tiles.len() as u16 {
                return Err(FixtureError::new(format!(
                    "changed index {index} is outside board of {} cells",
                    board.tiles.len()
                )));
            }
            indices.push(index);
        }
        indices
    };

    Ok(Fixture {
        name,
        region,
        level,
        budget,
        spent,
        route,
        changed,
        crystal_count,
        rows,
        board,
    })
}
