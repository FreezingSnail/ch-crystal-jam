//! Pack v1 level record and pack codec, plus a separate extended host codec.
//!
//! # Legacy pack v1
//!
//! A record is a three-byte header (width, height, budget) followed by
//! four-bit tile codes in row-major order, low nibble first across row
//! boundaries. The unused high nibble of an odd-cell record is zero. A pack
//! is a little-endian `u16` offset table with `n + 1` entries (including the
//! final end offset) followed by the concatenated records. Legacy records are
//! capped at 18x16 / 288 cells and tile codes 0..=8; the v1 codec rejects the
//! newer gem and tunnel codes on both encode and decode.
//!
//! # Extended host pack v2
//!
//! The extended format is deliberately distinct so legacy and extended bytes
//! can never be confused:
//!
//! * Record: `[version = 2][width u8][height u8][budget u8]` followed by
//!   four-bit tile codes in row-major order, low nibble first across row
//!   boundaries (same nibble order as v1). Axes are `1..=255` and the cell
//!   count `width * height` must be `<= 900` (rule-level limit, independent
//!   of campaign policy ceilings). The budget is `1..=254` (`MAX_ENERGY`).
//!   Tile codes are `0..=13` matching the [`Tile`] enum discriminants, so old
//!   codes `0..=8` keep their meaning and codes `14`/`15` are rejected. For an
//!   odd cell count the unused high nibble of the final data byte must be
//!   zero.
//! * Pack: `[version = 2][record_count u16 LE]` followed by a little-endian
//!   `u16` offset table with `record_count + 1` entries (first zero, final
//!   equal to the record-area length, monotonic, and within the area) relative
//!   to the record area, followed by concatenated extended records. The
//!   record area and every offset must fit in `u16`.
//!
//! `encode_extended_record` / `decode_extended_record` handle one record and
//! `encode_extended_pack` / `decode_extended_pack` handle packs. The legacy
//! [`encode_record`] / [`decode_record`] / [`encode_pack`] / [`decode_pack`]
//! APIs, [`PACK_VERSION`], and their limits are unchanged.

use std::fmt;

use crate::rules::{Board, Tile, MAX_CELLS, MAX_ENERGY, MAX_HEIGHT, MAX_WIDTH};

/// Historical pack v1 record limits: 18x16 / 288 cells.
const CODEC_MAX_WIDTH: u16 = 18;
const CODEC_MAX_HEIGHT: u16 = 16;
const CODEC_MAX_CELLS: usize = 288;

/// Version of the pack layout described in this module.
pub const PACK_VERSION: u8 = 1;

/// Version discriminator for the extended host record and pack format.
pub const EXTENDED_PACK_VERSION: u8 = 2;

/// Decoded level record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelRecord {
    pub width: u8,
    pub height: u8,
    pub budget: u16,
    pub tiles: Vec<Tile>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodecError {
    InvalidWidth {
        width: u16,
    },
    InvalidHeight {
        height: u16,
    },
    BudgetOutOfRange {
        budget: u16,
    },
    InvalidTileCount {
        expected: usize,
        found: usize,
    },
    InvalidTileCode {
        code: u8,
        cell: usize,
    },
    NonZeroPadding {
        value: u8,
    },
    TruncatedRecord {
        expected: usize,
        found: usize,
    },
    RecordLengthMismatch {
        expected: usize,
        found: usize,
    },
    TruncatedOffsetTable {
        record_count: usize,
        found: usize,
    },
    FirstOffsetNonZero {
        offset: u16,
    },
    NonMonotonicOffsets {
        index: usize,
        previous: u16,
        current: u16,
    },
    OffsetOutOfBounds {
        index: usize,
        offset: u16,
        area_len: usize,
    },
    TrailingBytes {
        expected: usize,
        found: usize,
    },
    PackTooLarge {
        size: usize,
    },
    InvalidBoard(String),
    VersionMismatch {
        expected: u8,
        found: u8,
    },
    ExtendedWidthOutOfRange {
        width: u16,
    },
    ExtendedHeightOutOfRange {
        height: u16,
    },
    ExtendedBudgetOutOfRange {
        budget: u16,
    },
    AreaOutOfRange {
        width: u16,
        height: u16,
    },
    AreaOverflow {
        width: u16,
        height: u16,
    },
    RecordCountMismatch {
        expected: usize,
        found: usize,
    },
    RecordCountOverflow {
        count: usize,
    },
    TruncatedPackHeader {
        expected: usize,
        found: usize,
    },
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CodecError::InvalidWidth { width } => {
                write!(f, "width {width} is outside 1..={CODEC_MAX_WIDTH}")
            }
            CodecError::InvalidHeight { height } => {
                write!(f, "height {height} is outside 1..={CODEC_MAX_HEIGHT}")
            }
            CodecError::BudgetOutOfRange { budget } => {
                write!(f, "budget {budget} is outside 1..=255")
            }
            CodecError::InvalidTileCount { expected, found } => {
                write!(f, "expected {expected} tiles, found {found}")
            }
            CodecError::InvalidTileCode { code, cell } => {
                write!(f, "invalid tile code {code} at cell {cell}")
            }
            CodecError::NonZeroPadding { value } => {
                write!(f, "unused high nibble is nonzero: 0x{value:x}")
            }
            CodecError::TruncatedRecord { expected, found } => {
                write!(
                    f,
                    "record truncated: expected {expected} bytes, found {found}"
                )
            }
            CodecError::RecordLengthMismatch { expected, found } => {
                write!(
                    f,
                    "record length mismatch: expected {expected} bytes, found {found}"
                )
            }
            CodecError::TruncatedOffsetTable {
                record_count,
                found,
            } => write!(
                f,
                "offset table for {record_count} records is truncated: {found} bytes"
            ),
            CodecError::FirstOffsetNonZero { offset } => {
                write!(f, "first offset is {offset}, expected 0")
            }
            CodecError::NonMonotonicOffsets {
                index,
                previous,
                current,
            } => write!(
                f,
                "offset {index} ({current}) precedes previous offset {previous}"
            ),
            CodecError::OffsetOutOfBounds {
                index,
                offset,
                area_len,
            } => write!(
                f,
                "offset {index} ({offset}) exceeds record area length {area_len}"
            ),
            CodecError::TrailingBytes { expected, found } => {
                write!(
                    f,
                    "record area has trailing bytes: final offset {expected}, area {found}"
                )
            }
            CodecError::PackTooLarge { size } => {
                write!(f, "pack size {size} exceeds addressable offset range")
            }
            CodecError::InvalidBoard(message) => {
                write!(f, "invalid board: {message}")
            }
            CodecError::VersionMismatch { expected, found } => {
                write!(
                    f,
                    "pack version {found} does not match expected version {expected}"
                )
            }
            CodecError::ExtendedWidthOutOfRange { width } => {
                write!(f, "extended width {width} is outside 1..={MAX_WIDTH}")
            }
            CodecError::ExtendedHeightOutOfRange { height } => {
                write!(f, "extended height {height} is outside 1..={MAX_HEIGHT}")
            }
            CodecError::ExtendedBudgetOutOfRange { budget } => {
                write!(f, "extended budget {budget} is outside 1..={MAX_ENERGY}")
            }
            CodecError::AreaOutOfRange { width, height } => {
                write!(
                    f,
                    "extended board area {width}x{height} exceeds the {MAX_CELLS}-cell limit"
                )
            }
            CodecError::AreaOverflow { width, height } => {
                write!(f, "extended board area {width}x{height} overflows")
            }
            CodecError::RecordCountMismatch { expected, found } => {
                write!(f, "record count {found} does not match expected {expected}")
            }
            CodecError::RecordCountOverflow { count } => {
                write!(f, "record count {count} exceeds the u16 pack header range")
            }
            CodecError::TruncatedPackHeader { expected, found } => {
                write!(
                    f,
                    "extended pack header truncated: expected {expected} bytes, found {found}"
                )
            }
        }
    }
}

impl std::error::Error for CodecError {}

fn validate_dimensions(width: u16, height: u16) -> Result<(), CodecError> {
    if width == 0 || width > CODEC_MAX_WIDTH {
        return Err(CodecError::InvalidWidth { width });
    }
    if height == 0 || height > CODEC_MAX_HEIGHT {
        return Err(CodecError::InvalidHeight { height });
    }
    debug_assert!(
        width as usize * height as usize <= CODEC_MAX_CELLS,
        "pack v1 dimensions exceed the 288-cell record limit"
    );
    Ok(())
}

fn validate_budget(budget: u16) -> Result<(), CodecError> {
    if !(1..=255).contains(&budget) {
        return Err(CodecError::BudgetOutOfRange { budget });
    }
    Ok(())
}

fn validate_extended_dimensions(width: u16, height: u16) -> Result<usize, CodecError> {
    if width == 0 || width > MAX_WIDTH {
        return Err(CodecError::ExtendedWidthOutOfRange { width });
    }
    if height == 0 || height > MAX_HEIGHT {
        return Err(CodecError::ExtendedHeightOutOfRange { height });
    }
    let cells = (width as usize)
        .checked_mul(height as usize)
        .ok_or(CodecError::AreaOverflow { width, height })?;
    if cells > MAX_CELLS as usize {
        return Err(CodecError::AreaOutOfRange { width, height });
    }
    Ok(cells)
}

fn validate_extended_budget(budget: u16) -> Result<(), CodecError> {
    if !(1..=MAX_ENERGY).contains(&budget) {
        return Err(CodecError::ExtendedBudgetOutOfRange { budget });
    }
    Ok(())
}

fn extended_tile_from_code(code: u8) -> Option<Tile> {
    match code {
        0 => Some(Tile::Start),
        1 => Some(Tile::Exit),
        2 => Some(Tile::Dirt),
        3 => Some(Tile::Stone),
        4 => Some(Tile::Basalt),
        5 => Some(Tile::Bedrock),
        6 => Some(Tile::Sapphire),
        7 => Some(Tile::Ruby),
        8 => Some(Tile::Emerald),
        9 => Some(Tile::Amethyst),
        10 => Some(Tile::Tunnel),
        11 => Some(Tile::Topaz),
        12 => Some(Tile::Quartz),
        13 => Some(Tile::Aquamarine),
        _ => None,
    }
}

const EXTENDED_RECORD_HEADER_LEN: usize = 4;
const EXTENDED_PACK_HEADER_LEN: usize = 3;

/// Encoded length of a record with the given dimensions.
pub fn record_len(width: u8, height: u8) -> Result<usize, CodecError> {
    validate_dimensions(width as u16, height as u16)?;
    let cells = width as usize * height as usize;
    Ok(3 + (cells + 1) / 2)
}

impl LevelRecord {
    pub fn from_board(board: &Board, budget: u16) -> Result<LevelRecord, CodecError> {
        validate_dimensions(board.width, board.height)?;
        validate_budget(budget)?;
        let cells = board.width as usize * board.height as usize;
        if board.tiles.len() != cells {
            return Err(CodecError::InvalidTileCount {
                expected: cells,
                found: board.tiles.len(),
            });
        }
        Ok(LevelRecord {
            width: board.width as u8,
            height: board.height as u8,
            budget,
            tiles: board.tiles.clone(),
        })
    }

    /// Rebuild a logical board, validating one start, one exit and at least
    /// one crystal via [`Board::parse`].
    pub fn to_board(&self) -> Result<Board, CodecError> {
        validate_dimensions(self.width as u16, self.height as u16)?;
        validate_budget(self.budget)?;
        let width = self.width as usize;
        let height = self.height as usize;
        let cells = width * height;
        if self.tiles.len() != cells {
            return Err(CodecError::InvalidTileCount {
                expected: cells,
                found: self.tiles.len(),
            });
        }
        let mut text = String::with_capacity(cells + height.saturating_sub(1));
        for row in 0..height {
            if row > 0 {
                text.push('\n');
            }
            for col in 0..width {
                text.push(self.tiles[row * width + col].symbol());
            }
        }
        Board::parse(&text).map_err(|err| CodecError::InvalidBoard(err.to_string()))
    }

    /// Build a level record for the extended v2 format from a board whose
    /// dimensions fit the rule-level limits (`1..=255` axes, `<= 900` cells).
    /// Also validates the board content (start, exit, at least one crystal) by
    /// round-tripping through [`Board::parse`].
    pub fn from_board_extended(board: &Board, budget: u16) -> Result<LevelRecord, CodecError> {
        let cells = validate_extended_dimensions(board.width, board.height)?;
        validate_extended_budget(budget)?;
        if board.tiles.len() != cells {
            return Err(CodecError::InvalidTileCount {
                expected: cells,
                found: board.tiles.len(),
            });
        }
        let text = board.rows().join("\n");
        Board::parse(&text).map_err(|err| CodecError::InvalidBoard(err.to_string()))?;
        Ok(LevelRecord {
            width: board.width as u8,
            height: board.height as u8,
            budget,
            tiles: board.tiles.clone(),
        })
    }

    /// Rebuild a logical board for the extended v2 format, validating start,
    /// exit, crystal content, dimensions and budget.
    pub fn to_board_extended(&self) -> Result<Board, CodecError> {
        let cells = validate_extended_dimensions(self.width as u16, self.height as u16)?;
        validate_extended_budget(self.budget)?;
        if self.tiles.len() != cells {
            return Err(CodecError::InvalidTileCount {
                expected: cells,
                found: self.tiles.len(),
            });
        }
        let width = self.width as usize;
        let height = self.height as usize;
        let mut text = String::with_capacity(cells + height.saturating_sub(1));
        for row in 0..height {
            if row > 0 {
                text.push('\n');
            }
            for col in 0..width {
                text.push(self.tiles[row * width + col].symbol());
            }
        }
        Board::parse(&text).map_err(|err| CodecError::InvalidBoard(err.to_string()))
    }
}

/// Encode one legacy v1 record: width, height, budget, then low-first nibbles.
pub fn encode_record(record: &LevelRecord) -> Result<Vec<u8>, CodecError> {
    validate_dimensions(record.width as u16, record.height as u16)?;
    validate_budget(record.budget)?;
    let cells = record.width as usize * record.height as usize;
    if record.tiles.len() != cells {
        return Err(CodecError::InvalidTileCount {
            expected: cells,
            found: record.tiles.len(),
        });
    }
    for (cell, tile) in record.tiles.iter().enumerate() {
        let code = tile.code();
        if code > 8 {
            return Err(CodecError::InvalidTileCode { code, cell });
        }
    }
    let mut out = Vec::with_capacity(3 + (cells + 1) / 2);
    out.push(record.width);
    out.push(record.height);
    out.push(record.budget as u8);
    for pair in record.tiles.chunks(2) {
        let low = pair[0].code();
        let high = if pair.len() == 2 { pair[1].code() } else { 0 };
        out.push(low | (high << 4));
    }
    Ok(out)
}

/// Decode one record, requiring the exact expected length.
pub fn decode_record(bytes: &[u8]) -> Result<LevelRecord, CodecError> {
    if bytes.len() < 3 {
        return Err(CodecError::TruncatedRecord {
            expected: 3,
            found: bytes.len(),
        });
    }
    let width = bytes[0];
    let height = bytes[1];
    let budget = bytes[2] as u16;
    validate_dimensions(width as u16, height as u16)?;
    validate_budget(budget)?;
    let cells = width as usize * height as usize;
    let expected = 3 + (cells + 1) / 2;
    if bytes.len() < expected {
        return Err(CodecError::TruncatedRecord {
            expected,
            found: bytes.len(),
        });
    }
    if bytes.len() > expected {
        return Err(CodecError::RecordLengthMismatch {
            expected,
            found: bytes.len(),
        });
    }
    let data = &bytes[3..];
    if cells % 2 == 1 {
        let high = data[data.len() - 1] >> 4;
        if high != 0 {
            return Err(CodecError::NonZeroPadding { value: high });
        }
    }
    let mut tiles = Vec::with_capacity(cells);
    for cell in 0..cells {
        let byte = data[cell / 2];
        let code = if cell % 2 == 0 {
            byte & 0x0f
        } else {
            byte >> 4
        };
        let tile = Tile::try_from_code(code).ok_or(CodecError::InvalidTileCode { code, cell })?;
        tiles.push(tile);
    }
    Ok(LevelRecord {
        width,
        height,
        budget,
        tiles,
    })
}

/// Encode records with a little-endian `u16` offset table including the final
/// end offset relative to the record area.
pub fn encode_pack(records: &[LevelRecord]) -> Result<Vec<u8>, CodecError> {
    let encoded: Vec<Vec<u8>> = records
        .iter()
        .map(encode_record)
        .collect::<Result<Vec<_>, _>>()?;
    let entries = records
        .len()
        .checked_add(1)
        .ok_or(CodecError::PackTooLarge { size: usize::MAX })?;
    let table_len = entries
        .checked_mul(2)
        .ok_or(CodecError::PackTooLarge { size: usize::MAX })?;
    let mut area_len = 0usize;
    for record in &encoded {
        area_len = area_len
            .checked_add(record.len())
            .ok_or(CodecError::PackTooLarge { size: usize::MAX })?;
    }
    let total = table_len
        .checked_add(area_len)
        .ok_or(CodecError::PackTooLarge { size: usize::MAX })?;
    if area_len > u16::MAX as usize {
        return Err(CodecError::PackTooLarge { size: total });
    }
    let mut out = Vec::with_capacity(total);
    let mut offset = 0u16;
    out.extend_from_slice(&offset.to_le_bytes());
    for record in &encoded {
        offset = offset
            .checked_add(record.len() as u16)
            .ok_or(CodecError::PackTooLarge { size: total })?;
        out.extend_from_slice(&offset.to_le_bytes());
    }
    for record in &encoded {
        out.extend_from_slice(record);
    }
    Ok(out)
}

/// Decode a pack with the given record count, checking offsets, ordering,
/// bounds, final offset and exact record lengths.
pub fn decode_pack(bytes: &[u8], record_count: usize) -> Result<Vec<LevelRecord>, CodecError> {
    let entries = record_count
        .checked_add(1)
        .ok_or(CodecError::TruncatedOffsetTable {
            record_count,
            found: bytes.len(),
        })?;
    let table_len = entries
        .checked_mul(2)
        .ok_or(CodecError::TruncatedOffsetTable {
            record_count,
            found: bytes.len(),
        })?;
    if bytes.len() < table_len {
        return Err(CodecError::TruncatedOffsetTable {
            record_count,
            found: bytes.len(),
        });
    }
    let mut offsets = Vec::with_capacity(entries);
    for index in 0..entries {
        let lo = bytes[index * 2] as u16;
        let hi = bytes[index * 2 + 1] as u16;
        offsets.push(lo | (hi << 8));
    }
    let area = &bytes[table_len..];
    let area_len = area.len();
    if offsets[0] != 0 {
        return Err(CodecError::FirstOffsetNonZero { offset: offsets[0] });
    }
    for index in 1..entries {
        if offsets[index] < offsets[index - 1] {
            return Err(CodecError::NonMonotonicOffsets {
                index,
                previous: offsets[index - 1],
                current: offsets[index],
            });
        }
    }
    for (index, &offset) in offsets.iter().enumerate() {
        if offset as usize > area_len {
            return Err(CodecError::OffsetOutOfBounds {
                index,
                offset,
                area_len,
            });
        }
    }
    let final_offset = offsets[entries - 1] as usize;
    if final_offset != area_len {
        return Err(CodecError::TrailingBytes {
            expected: final_offset,
            found: area_len,
        });
    }
    let mut records = Vec::with_capacity(record_count);
    for index in 0..record_count {
        let start = offsets[index] as usize;
        let end = offsets[index + 1] as usize;
        records.push(decode_record(&area[start..end])?);
    }
    Ok(records)
}

/// Encoded length of an extended v2 record with the given dimensions.
pub fn extended_record_len(width: u8, height: u8) -> Result<usize, CodecError> {
    let cells = validate_extended_dimensions(width as u16, height as u16)?;
    let data_len = cells
        .checked_add(1)
        .ok_or(CodecError::PackTooLarge { size: usize::MAX })?
        / 2;
    EXTENDED_RECORD_HEADER_LEN
        .checked_add(data_len)
        .ok_or(CodecError::PackTooLarge { size: usize::MAX })
}

/// Encode one extended v2 record: version, width, height, budget, then
/// low-first nibbles with zero high-nibble padding for odd cell counts.
pub fn encode_extended_record(record: &LevelRecord) -> Result<Vec<u8>, CodecError> {
    let cells = validate_extended_dimensions(record.width as u16, record.height as u16)?;
    validate_extended_budget(record.budget)?;
    if record.tiles.len() != cells {
        return Err(CodecError::InvalidTileCount {
            expected: cells,
            found: record.tiles.len(),
        });
    }
    for (cell, tile) in record.tiles.iter().enumerate() {
        let code = tile.code();
        if extended_tile_from_code(code).is_none() {
            return Err(CodecError::InvalidTileCode { code, cell });
        }
    }
    let data_len = cells
        .checked_add(1)
        .ok_or(CodecError::PackTooLarge { size: usize::MAX })?
        / 2;
    let mut out = Vec::with_capacity(EXTENDED_RECORD_HEADER_LEN + data_len);
    out.push(EXTENDED_PACK_VERSION);
    out.push(record.width);
    out.push(record.height);
    out.push(record.budget as u8);
    for pair in record.tiles.chunks(2) {
        let low = pair[0].code();
        let high = if pair.len() == 2 { pair[1].code() } else { 0 };
        out.push(low | (high << 4));
    }
    Ok(out)
}

/// Decode one extended v2 record, requiring the exact expected length,
/// matching version, valid dimensions/budget/codes and zero padding.
pub fn decode_extended_record(bytes: &[u8]) -> Result<LevelRecord, CodecError> {
    if bytes.is_empty() {
        return Err(CodecError::TruncatedRecord {
            expected: EXTENDED_RECORD_HEADER_LEN,
            found: 0,
        });
    }
    if bytes[0] != EXTENDED_PACK_VERSION {
        return Err(CodecError::VersionMismatch {
            expected: EXTENDED_PACK_VERSION,
            found: bytes[0],
        });
    }
    if bytes.len() < EXTENDED_RECORD_HEADER_LEN {
        return Err(CodecError::TruncatedRecord {
            expected: EXTENDED_RECORD_HEADER_LEN,
            found: bytes.len(),
        });
    }
    let width = bytes[1];
    let height = bytes[2];
    let budget = bytes[3] as u16;
    let cells = validate_extended_dimensions(width as u16, height as u16)?;
    validate_extended_budget(budget)?;
    let data_len = cells
        .checked_add(1)
        .ok_or(CodecError::PackTooLarge { size: usize::MAX })?
        / 2;
    let expected = EXTENDED_RECORD_HEADER_LEN
        .checked_add(data_len)
        .ok_or(CodecError::PackTooLarge { size: usize::MAX })?;
    if bytes.len() < expected {
        return Err(CodecError::TruncatedRecord {
            expected,
            found: bytes.len(),
        });
    }
    if bytes.len() > expected {
        return Err(CodecError::RecordLengthMismatch {
            expected,
            found: bytes.len(),
        });
    }
    let data = &bytes[EXTENDED_RECORD_HEADER_LEN..];
    if cells % 2 == 1 {
        let high = data[data.len() - 1] >> 4;
        if high != 0 {
            return Err(CodecError::NonZeroPadding { value: high });
        }
    }
    let mut tiles = Vec::with_capacity(cells);
    for cell in 0..cells {
        let byte = data[cell / 2];
        let code = if cell % 2 == 0 {
            byte & 0x0f
        } else {
            byte >> 4
        };
        let tile =
            extended_tile_from_code(code).ok_or(CodecError::InvalidTileCode { code, cell })?;
        tiles.push(tile);
    }
    Ok(LevelRecord {
        width,
        height,
        budget,
        tiles,
    })
}

/// Encode extended v2 records with a version/count header and a little-endian
/// `u16` offset table including the final end offset relative to the area.
pub fn encode_extended_pack(records: &[LevelRecord]) -> Result<Vec<u8>, CodecError> {
    let count = records.len();
    if count > u16::MAX as usize {
        return Err(CodecError::RecordCountOverflow { count });
    }
    let encoded: Vec<Vec<u8>> = records
        .iter()
        .map(encode_extended_record)
        .collect::<Result<Vec<_>, _>>()?;
    let entries = count
        .checked_add(1)
        .ok_or(CodecError::RecordCountOverflow { count })?;
    let table_len = entries
        .checked_mul(2)
        .ok_or(CodecError::PackTooLarge { size: usize::MAX })?;
    let mut area_len = 0usize;
    for record in &encoded {
        area_len = area_len
            .checked_add(record.len())
            .ok_or(CodecError::PackTooLarge { size: usize::MAX })?;
    }
    let total = EXTENDED_PACK_HEADER_LEN
        .checked_add(table_len)
        .and_then(|value| value.checked_add(area_len))
        .ok_or(CodecError::PackTooLarge { size: usize::MAX })?;
    if area_len > u16::MAX as usize {
        return Err(CodecError::PackTooLarge { size: total });
    }
    let mut out = Vec::with_capacity(total);
    out.push(EXTENDED_PACK_VERSION);
    out.extend_from_slice(&(count as u16).to_le_bytes());
    let mut offset = 0u16;
    out.extend_from_slice(&offset.to_le_bytes());
    for record in &encoded {
        if record.len() > u16::MAX as usize {
            return Err(CodecError::PackTooLarge { size: total });
        }
        offset = offset
            .checked_add(record.len() as u16)
            .ok_or(CodecError::PackTooLarge { size: total })?;
        out.extend_from_slice(&offset.to_le_bytes());
    }
    debug_assert_eq!(offset as usize, area_len);
    for record in &encoded {
        out.extend_from_slice(record);
    }
    Ok(out)
}

/// Decode an extended v2 pack, requiring the matching version and record count
/// and checking offsets, ordering, bounds, final offset and exact record
/// lengths.
pub fn decode_extended_pack(
    bytes: &[u8],
    record_count: usize,
) -> Result<Vec<LevelRecord>, CodecError> {
    if bytes.is_empty() {
        return Err(CodecError::TruncatedPackHeader {
            expected: EXTENDED_PACK_HEADER_LEN,
            found: 0,
        });
    }
    if bytes[0] != EXTENDED_PACK_VERSION {
        return Err(CodecError::VersionMismatch {
            expected: EXTENDED_PACK_VERSION,
            found: bytes[0],
        });
    }
    if bytes.len() < EXTENDED_PACK_HEADER_LEN {
        return Err(CodecError::TruncatedPackHeader {
            expected: EXTENDED_PACK_HEADER_LEN,
            found: bytes.len(),
        });
    }
    let embedded_count = u16::from_le_bytes([bytes[1], bytes[2]]) as usize;
    if embedded_count != record_count {
        return Err(CodecError::RecordCountMismatch {
            expected: record_count,
            found: embedded_count,
        });
    }
    let entries = record_count
        .checked_add(1)
        .ok_or(CodecError::RecordCountOverflow {
            count: record_count,
        })?;
    let table_len = entries
        .checked_mul(2)
        .ok_or(CodecError::PackTooLarge { size: usize::MAX })?;
    let area_start = EXTENDED_PACK_HEADER_LEN
        .checked_add(table_len)
        .ok_or(CodecError::PackTooLarge { size: usize::MAX })?;
    if bytes.len() < area_start {
        return Err(CodecError::TruncatedOffsetTable {
            record_count,
            found: bytes.len(),
        });
    }
    let mut offsets = Vec::with_capacity(entries);
    for index in 0..entries {
        let pos = EXTENDED_PACK_HEADER_LEN + index * 2;
        offsets.push(u16::from_le_bytes([bytes[pos], bytes[pos + 1]]));
    }
    let area = &bytes[area_start..];
    let area_len = area.len();
    if offsets[0] != 0 {
        return Err(CodecError::FirstOffsetNonZero { offset: offsets[0] });
    }
    for index in 1..entries {
        if offsets[index] < offsets[index - 1] {
            return Err(CodecError::NonMonotonicOffsets {
                index,
                previous: offsets[index - 1],
                current: offsets[index],
            });
        }
    }
    for (index, &offset) in offsets.iter().enumerate() {
        if offset as usize > area_len {
            return Err(CodecError::OffsetOutOfBounds {
                index,
                offset,
                area_len,
            });
        }
    }
    let final_offset = offsets[entries - 1] as usize;
    if final_offset != area_len {
        return Err(CodecError::TrailingBytes {
            expected: final_offset,
            found: area_len,
        });
    }
    let mut records = Vec::with_capacity(record_count);
    for index in 0..record_count {
        let start = offsets[index] as usize;
        let end = offsets[index + 1] as usize;
        records.push(decode_extended_record(&area[start..end])?);
    }
    Ok(records)
}

/// Emit a deterministic C++ header containing the exact bytes as an array and
/// a size constant.
pub fn emit_cpp_array(name: &str, bytes: &[u8]) -> String {
    let mut out = String::new();
    out.push_str("#pragma once\n\n");
    out.push_str("#include <stdint.h>\n\n");
    out.push_str(&format!(
        "static const uint8_t {name}[{}] = {{\n",
        bytes.len()
    ));
    for chunk in bytes.chunks(12) {
        out.push_str("   ");
        for byte in chunk {
            out.push_str(&format!(" 0x{byte:02x},"));
        }
        out.push('\n');
    }
    out.push_str("};\n");
    out.push_str(&format!(
        "static const uint16_t {name}_SIZE = {};\n",
        bytes.len()
    ));
    out
}
