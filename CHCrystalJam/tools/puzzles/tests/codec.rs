use std::fs;
use std::path::PathBuf;

use coreward_puzzles::codec::{
    decode_extended_pack, decode_extended_record, encode_extended_pack, encode_extended_record,
    extended_record_len, EXTENDED_PACK_VERSION,
};
use coreward_puzzles::{
    decode_pack, decode_record, emit_cpp_array, encode_pack, encode_record, parse_fixture,
    record_len, Board, CodecError, Fixture, LevelRecord, Tile, PACK_VERSION,
};

const ALL_TILES: [Tile; 9] = [
    Tile::Start,
    Tile::Exit,
    Tile::Dirt,
    Tile::Stone,
    Tile::Basalt,
    Tile::Bedrock,
    Tile::Sapphire,
    Tile::Ruby,
    Tile::Emerald,
];

fn fixture(name: &str) -> Fixture {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name);
    let text = fs::read_to_string(&path).expect("read fixture");
    parse_fixture(&text).expect("parse fixture")
}

fn record(width: u8, height: u8, budget: u16) -> LevelRecord {
    let tiles = ALL_TILES
        .iter()
        .cycle()
        .take(width as usize * height as usize)
        .copied()
        .collect();
    LevelRecord {
        width,
        height,
        budget,
        tiles,
    }
}

fn extract_hex_bytes(source: &str) -> Vec<u8> {
    let start = source.find("= {").expect("array start") + 3;
    let end = source[start..].find("};").expect("array end") + start;
    let body = &source[start..end];
    let mut bytes = Vec::new();
    for token in body.split(|c: char| c == ',' || c.is_whitespace()) {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        let hex = token
            .strip_prefix("0x")
            .unwrap_or_else(|| panic!("unexpected token {token:?}"));
        assert_eq!(hex.len(), 2, "token {token:?}");
        bytes.push(u8::from_str_radix(hex, 16).expect("hex byte"));
    }
    bytes
}

#[test]
fn round_trips_mixed_records_and_exact_lengths() {
    assert_eq!(PACK_VERSION, 1);

    for name in ["r0_l0_blue_seam.txt", "r0_l1_dogleg.txt"] {
        let fixture = fixture(name);
        let encoded_budget = fixture.budget;
        let record = LevelRecord::from_board(&fixture.board, encoded_budget).expect("from_board");
        let bytes = encode_record(&record).expect("encode fixture record");
        assert_eq!(bytes.len(), 39, "{name}");
        assert_eq!(record_len(9, 8).unwrap(), 39);
        let decoded = decode_record(&bytes).expect("decode fixture record");
        assert_eq!(decoded, record);
        assert_eq!(decoded.tiles, fixture.board.tiles);
        assert_eq!(decoded.to_board().expect("to_board"), fixture.board);
    }

    let cases = [
        (12u8, 10u8, 13u16, 63usize),
        (18, 16, 255, 147),
        (3, 1, 1, 5),
        (7, 5, 200, 21),
        (3, 3, 255, 8),
        (1, 1, 1, 4),
    ];
    let mut mixed = Vec::new();
    for (width, height, budget, expected_len) in cases {
        let rec = record(width, height, budget);
        let bytes = encode_record(&rec).expect("encode mixed record");
        assert_eq!(bytes.len(), expected_len, "{width}x{height}");
        assert_eq!(record_len(width, height).unwrap(), expected_len);
        let decoded = decode_record(&bytes).expect("decode mixed record");
        assert_eq!(decoded.tiles, rec.tiles);
        assert_eq!(decoded, rec);
        mixed.push(rec);
    }

    let pack = encode_pack(&mixed).expect("encode mixed pack");
    assert_eq!(
        decode_pack(&pack, mixed.len()).expect("decode mixed pack"),
        mixed
    );
    let empty = encode_pack(&[]).expect("encode empty pack");
    assert_eq!(empty, vec![0, 0]);
    assert_eq!(decode_pack(&empty, 0).expect("decode empty pack"), vec![]);
}

#[test]
fn pack_demonstrates_443_bytes_with_offsets_and_nibble_order() {
    let small_names = [
        "r0_l0_blue_seam.txt",
        "r0_l1_dogleg.txt",
        "r0_l2_forked_vein.txt",
        "r1_l0_first_spark.txt",
        "r1_l1_crossfire.txt",
        "r1_l2_fuse_box.txt",
    ];
    let mut records = Vec::new();
    for name in small_names {
        let fixture = fixture(name);
        assert_eq!(fixture.board.width, 9);
        assert_eq!(fixture.board.height, 8);
        let rec = LevelRecord::from_board(&fixture.board, fixture.budget).expect("small record");
        assert_eq!(encode_record(&rec).unwrap().len(), 39);
        records.push(rec);
    }
    for (index, budget) in [13u16, 48, 249].into_iter().enumerate() {
        let rec = record(12, 10, budget);
        assert_eq!(encode_record(&rec).unwrap().len(), 63, "medium {index}");
        records.push(rec);
    }

    let pack = encode_pack(&records).expect("encode review pack");
    assert_eq!(pack.len(), 443);
    let table_len = 2 * (records.len() + 1);
    assert_eq!(table_len, 20);
    let offsets: Vec<u16> = (0..records.len() + 1)
        .map(|index| u16::from_le_bytes([pack[index * 2], pack[index * 2 + 1]]))
        .collect();
    assert_eq!(offsets, vec![0, 39, 78, 117, 156, 195, 234, 297, 360, 423]);
    assert_eq!(offsets[0], 0);
    for index in 1..7 {
        assert_eq!(offsets[index] - offsets[index - 1], 39);
    }
    for index in 7..10 {
        assert_eq!(offsets[index] - offsets[index - 1], 63);
    }
    assert_eq!(*offsets.last().unwrap(), 423);
    assert_eq!(pack.len(), table_len + 423);

    let area = &pack[table_len..];
    for index in 0..records.len() {
        let start = offsets[index] as usize;
        let end = offsets[index + 1] as usize;
        let slice = &area[start..end];
        let expected = 3 + (slice[0] as usize * slice[1] as usize + 1) / 2;
        assert_eq!(slice.len(), expected, "record {index}");
    }

    let decoded = decode_pack(&pack, records.len()).expect("decode review pack");
    assert_eq!(decoded, records);

    // Odd-cell 3x3 record: pairs are low, then high, with zero padding.
    let odd = LevelRecord {
        width: 3,
        height: 3,
        budget: 7,
        tiles: ALL_TILES.to_vec(),
    };
    assert_eq!(
        encode_record(&odd).unwrap(),
        vec![3, 3, 7, 0x10, 0x32, 0x54, 0x76, 0x08]
    );

    // Low-first nibbles continue across the 9x8 row boundary: cell 8 (row 0,
    // col 8) is the low nibble and cell 9 (row 1, col 0) is the high nibble.
    let wide = record(9, 8, 12);
    let encoded = encode_record(&wide).unwrap();
    assert_eq!(encoded.len(), 39);
    let boundary_byte = encoded[3 + 8 / 2];
    assert_eq!(boundary_byte & 0x0f, wide.tiles[8].code());
    assert_eq!(boundary_byte >> 4, wide.tiles[9].code());
    assert_eq!(
        boundary_byte,
        wide.tiles[8].code() | (wide.tiles[9].code() << 4)
    );

    // 7x5 has 35 cells; the unused high nibble of the final byte is zero.
    let odd_cells = record(7, 5, 12);
    let encoded = encode_record(&odd_cells).unwrap();
    assert_eq!(encoded.len(), 21);
    let last = encoded[20];
    assert_eq!(last >> 4, 0);
    assert_eq!(last & 0x0f, odd_cells.tiles[34].code());
    assert_eq!(decode_record(&encoded).unwrap(), odd_cells);
}

#[test]
fn emitted_cpp_array_matches_binary_pack_byte_for_byte() {
    let records = [record(9, 8, 12), record(3, 3, 5), record(12, 10, 20)];
    let pack = encode_pack(&records).unwrap();
    let emitted = emit_cpp_array("kCorewardPackV1", &pack);
    assert!(emitted.contains(&format!(
        "static const uint8_t kCorewardPackV1[{}]",
        pack.len()
    )));
    assert!(emitted.contains(&format!(
        "static const uint16_t kCorewardPackV1_SIZE = {};",
        pack.len()
    )));
    assert_eq!(emit_cpp_array("kCorewardPackV1", &pack), emitted);
    let parsed = extract_hex_bytes(&emitted);
    assert_eq!(parsed, pack);
    assert_eq!(decode_pack(&parsed, records.len()).unwrap(), records);
}

#[test]
fn rejects_corrupt_offsets_and_wrong_record_lengths() {
    let records = [record(9, 8, 12), record(9, 8, 13), record(12, 10, 20)];
    let valid = encode_pack(&records).unwrap();
    assert_eq!(valid.len(), 2 * 4 + 39 + 39 + 63);

    // First offset must be zero.
    let mut corrupt = valid.clone();
    corrupt[0] = 1;
    assert_eq!(
        decode_pack(&corrupt, 3),
        Err(CodecError::FirstOffsetNonZero { offset: 1 })
    );

    // Offsets must be monotonic.
    let mut corrupt = valid.clone();
    corrupt[4..6].copy_from_slice(&30u16.to_le_bytes());
    assert_eq!(
        decode_pack(&corrupt, 3),
        Err(CodecError::NonMonotonicOffsets {
            index: 2,
            previous: 39,
            current: 30,
        })
    );

    // Final offset cannot exceed the record area.
    let mut corrupt = valid.clone();
    corrupt[6..8].copy_from_slice(&142u16.to_le_bytes());
    let area_len = 39 + 39 + 63;
    assert_eq!(
        decode_pack(&corrupt, 3),
        Err(CodecError::OffsetOutOfBounds {
            index: 3,
            offset: 142,
            area_len,
        })
    );

    // Final offset must match the record area length exactly.
    let mut corrupt = valid.clone();
    corrupt[6..8].copy_from_slice(&140u16.to_le_bytes());
    assert_eq!(
        decode_pack(&corrupt, 3),
        Err(CodecError::TrailingBytes {
            expected: 140,
            found: area_len,
        })
    );

    // Record slice length must equal the length computed from its own header.
    let single = encode_pack(&[record(9, 8, 12)]).unwrap();
    let mut wrong = single.clone();
    wrong[4] = 10; // width 10 x 8 expects 43 bytes; slice is 39
    assert_eq!(
        decode_pack(&wrong, 1),
        Err(CodecError::TruncatedRecord {
            expected: 43,
            found: 39,
        })
    );
    let mut wrong = single.clone();
    wrong[5] = 7; // width 9 x 7 expects 35 bytes; slice is 39
    assert_eq!(
        decode_pack(&wrong, 1),
        Err(CodecError::RecordLengthMismatch {
            expected: 35,
            found: 39,
        })
    );
}

#[test]
fn rejects_nonzero_padding_and_invalid_tile_codes() {
    let valid = vec![3, 3, 7, 0x10, 0x32, 0x54, 0x76, 0x08];
    assert!(decode_record(&valid).is_ok());

    let mut padded = valid.clone();
    padded[7] = 0x18;
    assert_eq!(
        decode_record(&padded),
        Err(CodecError::NonZeroPadding { value: 1 })
    );
    let mut padded = valid.clone();
    padded[7] = 0x98;
    assert_eq!(
        decode_record(&padded),
        Err(CodecError::NonZeroPadding { value: 9 })
    );

    let odd = LevelRecord {
        width: 3,
        height: 3,
        budget: 7,
        tiles: ALL_TILES.to_vec(),
    };
    let mut pack = encode_pack(&[odd]).unwrap();
    let last = pack.len() - 1;
    pack[last] |= 0x10;
    assert_eq!(
        decode_pack(&pack, 1),
        Err(CodecError::NonZeroPadding { value: 1 })
    );

    for code in 9u8..=15 {
        // Invalid low nibble at cell 0; cell 1 is a valid exit.
        let low = vec![2, 1, 1, code | (1 << 4)];
        assert_eq!(
            decode_record(&low),
            Err(CodecError::InvalidTileCode { code, cell: 0 }),
            "low code {code}"
        );
        // Invalid high nibble at cell 1; cell 0 is a valid start.
        let high = vec![2, 1, 1, code << 4];
        assert_eq!(
            decode_record(&high),
            Err(CodecError::InvalidTileCode { code, cell: 1 }),
            "high code {code}"
        );
    }
}

#[test]
fn rejects_invalid_budgets_dimensions_and_tile_counts() {
    let base = record(9, 8, 12);
    let mut bad = base.clone();
    bad.budget = 0;
    assert_eq!(
        encode_record(&bad),
        Err(CodecError::BudgetOutOfRange { budget: 0 })
    );
    bad.budget = 256;
    assert_eq!(
        encode_record(&bad),
        Err(CodecError::BudgetOutOfRange { budget: 256 })
    );
    assert_eq!(
        decode_record(&[2, 1, 0, 0x10]),
        Err(CodecError::BudgetOutOfRange { budget: 0 })
    );

    let fixture = fixture("r0_l0_blue_seam.txt");
    assert_eq!(
        LevelRecord::from_board(&fixture.board, 0),
        Err(CodecError::BudgetOutOfRange { budget: 0 })
    );
    assert_eq!(
        LevelRecord::from_board(&fixture.board, 256),
        Err(CodecError::BudgetOutOfRange { budget: 256 })
    );

    let bad = LevelRecord {
        width: 0,
        height: 1,
        budget: 5,
        tiles: vec![],
    };
    assert_eq!(
        encode_record(&bad),
        Err(CodecError::InvalidWidth { width: 0 })
    );
    let bad = LevelRecord {
        width: 19,
        height: 1,
        budget: 5,
        tiles: vec![Tile::Dirt; 19],
    };
    assert_eq!(
        encode_record(&bad),
        Err(CodecError::InvalidWidth { width: 19 })
    );
    let bad = LevelRecord {
        width: 3,
        height: 0,
        budget: 5,
        tiles: vec![],
    };
    assert_eq!(
        encode_record(&bad),
        Err(CodecError::InvalidHeight { height: 0 })
    );
    let bad = LevelRecord {
        width: 3,
        height: 17,
        budget: 5,
        tiles: vec![Tile::Dirt; 51],
    };
    assert_eq!(
        encode_record(&bad),
        Err(CodecError::InvalidHeight { height: 17 })
    );

    assert_eq!(
        decode_record(&[0, 1, 5]),
        Err(CodecError::InvalidWidth { width: 0 })
    );
    assert_eq!(
        decode_record(&[19, 1, 5]),
        Err(CodecError::InvalidWidth { width: 19 })
    );
    assert_eq!(
        decode_record(&[3, 0, 5]),
        Err(CodecError::InvalidHeight { height: 0 })
    );
    assert_eq!(
        decode_record(&[3, 17, 5]),
        Err(CodecError::InvalidHeight { height: 17 })
    );

    let bad = LevelRecord {
        width: 3,
        height: 3,
        budget: 5,
        tiles: vec![Tile::Dirt; 8],
    };
    assert_eq!(
        encode_record(&bad),
        Err(CodecError::InvalidTileCount {
            expected: 9,
            found: 8,
        })
    );
}

#[test]
fn rejects_truncated_tables_records_and_trailing_bytes() {
    let rec = record(9, 8, 12);
    let record_bytes = encode_record(&rec).unwrap();
    assert_eq!(record_bytes.len(), 39);
    assert_eq!(
        decode_record(&record_bytes[..38]),
        Err(CodecError::TruncatedRecord {
            expected: 39,
            found: 38,
        })
    );
    assert_eq!(
        decode_record(&record_bytes[..2]),
        Err(CodecError::TruncatedRecord {
            expected: 3,
            found: 2,
        })
    );
    let mut longer = record_bytes.clone();
    longer.push(0);
    assert_eq!(
        decode_record(&longer),
        Err(CodecError::RecordLengthMismatch {
            expected: 39,
            found: 40,
        })
    );

    let pack = encode_pack(&[rec]).unwrap();
    assert_eq!(pack.len(), 4 + 39);
    for cut in 0..4 {
        assert_eq!(
            decode_pack(&pack[..cut], 1),
            Err(CodecError::TruncatedOffsetTable {
                record_count: 1,
                found: cut,
            }),
            "table cut {cut}"
        );
    }
    assert_eq!(
        decode_pack(&pack[..pack.len() - 1], 1),
        Err(CodecError::OffsetOutOfBounds {
            index: 1,
            offset: 39,
            area_len: 38,
        })
    );
    let mut trailing = pack.clone();
    trailing.push(0xaa);
    assert_eq!(
        decode_pack(&trailing, 1),
        Err(CodecError::TrailingBytes {
            expected: 39,
            found: 40,
        })
    );
    assert!(decode_pack(&pack, 0).is_err());
    assert!(decode_pack(&pack, 2).is_err());
}

#[test]
fn encode_rejects_v1_unsupported_new_tile_codes() {
    for (tile, code, cell) in [(Tile::Amethyst, 9u8, 2usize), (Tile::Tunnel, 10u8, 4usize)] {
        let mut tiles = ALL_TILES.to_vec();
        tiles[cell] = tile;
        let rec = LevelRecord {
            width: 3,
            height: 3,
            budget: 5,
            tiles,
        };
        assert_eq!(
            encode_record(&rec),
            Err(CodecError::InvalidTileCode { code, cell })
        );
    }
}

const ALL_TILES_EXTENDED: [Tile; 14] = [
    Tile::Start,
    Tile::Exit,
    Tile::Dirt,
    Tile::Stone,
    Tile::Basalt,
    Tile::Bedrock,
    Tile::Sapphire,
    Tile::Ruby,
    Tile::Emerald,
    Tile::Amethyst,
    Tile::Tunnel,
    Tile::Topaz,
    Tile::Quartz,
    Tile::Aquamarine,
];

fn extended_record(width: u8, height: u8, budget: u16) -> LevelRecord {
    let tiles = ALL_TILES_EXTENDED
        .iter()
        .cycle()
        .take(width as usize * height as usize)
        .copied()
        .collect();
    LevelRecord {
        width,
        height,
        budget,
        tiles,
    }
}

#[test]
fn extended_records_round_trip_large_and_odd_dimensions() {
    assert_eq!(PACK_VERSION, 1);
    assert_eq!(EXTENDED_PACK_VERSION, 2);

    // Explicit code table: 0..=13 in low-first nibbles, low nibble first.
    let table = LevelRecord {
        width: 7,
        height: 2,
        budget: 254,
        tiles: ALL_TILES_EXTENDED.to_vec(),
    };
    assert_eq!(
        encode_extended_record(&table).unwrap(),
        vec![2, 7, 2, 254, 0x10, 0x32, 0x54, 0x76, 0x98, 0xba, 0xdc]
    );

    let cases = [
        (24u8, 20u8, 72u16),
        (26, 22, 96),
        (28, 24, 128),
        (30, 30, 254),
        (7, 5, 13),
        (25, 21, 200),
        (1, 1, 1),
        (255, 1, 254),
        (90, 10, 254),
        (3, 2, 5),
    ];
    let mut records = Vec::new();
    for (width, height, budget) in cases {
        let rec = extended_record(width, height, budget);
        let bytes = encode_extended_record(&rec).expect("encode extended record");
        let expected_len = 4 + (width as usize * height as usize + 1) / 2;
        assert_eq!(bytes.len(), expected_len, "{width}x{height}");
        assert_eq!(extended_record_len(width, height).unwrap(), expected_len);
        assert_eq!(bytes[0], EXTENDED_PACK_VERSION);
        let decoded = decode_extended_record(&bytes).expect("decode extended record");
        assert_eq!(decoded, rec, "{width}x{height}");
        records.push(rec);
    }

    // Odd cell count: unused high nibble of the final byte is zero.
    let odd = extended_record(7, 5, 12);
    let odd_bytes = encode_extended_record(&odd).unwrap();
    assert_eq!(odd_bytes.len(), 22);
    assert_eq!(odd_bytes[21] >> 4, 0);
    assert_eq!(odd_bytes[21] & 0x0f, odd.tiles[34].code());

    let pack = encode_extended_pack(&records).expect("encode extended pack");
    assert_eq!(pack[0], EXTENDED_PACK_VERSION);
    assert_eq!(
        decode_extended_pack(&pack, records.len()).expect("decode extended pack"),
        records
    );
    let empty = encode_extended_pack(&[]).expect("encode empty extended pack");
    assert_eq!(empty, vec![2, 0, 0, 0, 0]);
    assert_eq!(
        decode_extended_pack(&empty, 0).expect("decode empty extended pack"),
        vec![]
    );
}

#[test]
fn extended_boards_convert_and_replay_routes_unchanged() {
    // Mixed board with start, exit, all four terrain types, tunnel and all
    // seven gems across a 24-cell 8x3 field.
    let text = "@srgatqw\ndddooodd\n>.......";
    let board = Board::parse(text).expect("mixed board");
    assert_eq!(board.crystal_count(), 7);
    let record = LevelRecord::from_board_extended(&board, 12).expect("from_board_extended");
    let bytes = encode_extended_record(&record).expect("encode mixed board");
    let decoded = decode_extended_record(&bytes).expect("decode mixed board");
    assert_eq!(
        decoded.to_board_extended().expect("to_board_extended"),
        board
    );

    let route = "RDDR";
    let before = coreward_puzzles::replay_route(&board, 12, route, true).expect("replay before");
    let after = coreward_puzzles::replay_route(
        &decoded.to_board_extended().unwrap(),
        decoded.budget,
        route,
        true,
    )
    .expect("replay after");
    assert_eq!(after, before);

    // Winning extended board using a Topaz (code 11) and a paid cut.
    let win_board = Board::parse("@t>\n...\n...").expect("topaz board");
    let win_record = LevelRecord::from_board_extended(&win_board, 2).expect("win record");
    let pack = encode_extended_pack(&[win_record]).expect("win pack");
    let decoded_pack = decode_extended_pack(&pack, 1).expect("decode win pack");
    assert_eq!(decoded_pack.len(), 1);
    let decoded_board = decoded_pack[0].to_board_extended().expect("win board");
    let replay = coreward_puzzles::replay_route(&decoded_board, decoded_pack[0].budget, "RR", true)
        .expect("replay win");
    assert!(replay.won);
    assert_eq!(replay.spent, 2);
}

#[test]
fn extended_rejects_malformed_codes_padding_and_legacy_still_strict() {
    let rec = LevelRecord {
        width: 3,
        height: 3,
        budget: 7,
        tiles: ALL_TILES_EXTENDED[..9].to_vec(),
    };
    let valid = encode_extended_record(&rec).expect("valid 3x3 record");
    assert_eq!(valid.len(), 4 + 5);
    assert!(decode_extended_record(&valid).is_ok());

    // Codes 14 and 15 are invalid in either nibble position.
    for code in 14u8..=15 {
        let low = vec![2, 2, 1, 1, code | (1 << 4)];
        assert_eq!(
            decode_extended_record(&low),
            Err(CodecError::InvalidTileCode { code, cell: 0 }),
            "low code {code}"
        );
        let high = vec![2, 2, 1, 1, 0 | (code << 4)];
        assert_eq!(
            decode_extended_record(&high),
            Err(CodecError::InvalidTileCode { code, cell: 1 }),
            "high code {code}"
        );
    }

    // Nonzero high-nibble padding on an odd-cell record.
    let mut padded = valid.clone();
    let last = padded.len() - 1;
    padded[last] |= 0x10;
    assert_eq!(
        decode_extended_record(&padded),
        Err(CodecError::NonZeroPadding { value: 1 })
    );
    let mut padded = valid.clone();
    padded[last] |= 0x90;
    assert_eq!(
        decode_extended_record(&padded),
        Err(CodecError::NonZeroPadding { value: 9 })
    );

    // Legacy v1 still rejects all codes above 8.
    for (tile, code) in [
        (Tile::Amethyst, 9u8),
        (Tile::Tunnel, 10),
        (Tile::Topaz, 11),
        (Tile::Quartz, 12),
        (Tile::Aquamarine, 13),
    ] {
        let mut tiles = ALL_TILES.to_vec();
        tiles[0] = tile;
        let rec = LevelRecord {
            width: 3,
            height: 3,
            budget: 5,
            tiles,
        };
        assert_eq!(
            encode_record(&rec),
            Err(CodecError::InvalidTileCode { code, cell: 0 })
        );
        let low = vec![2, 1, 1, code | (1 << 4)];
        assert_eq!(
            decode_record(&low),
            Err(CodecError::InvalidTileCode { code, cell: 0 })
        );
    }

    // Legacy v1 still caps dimensions at 18x16.
    assert_eq!(
        encode_record(&extended_record(19, 1, 5)),
        Err(CodecError::InvalidWidth { width: 19 })
    );
    assert_eq!(
        encode_record(&extended_record(1, 17, 5)),
        Err(CodecError::InvalidHeight { height: 17 })
    );
}

#[test]
fn extended_pack_rejects_corrupted_offsets_counts_versions_and_truncation() {
    let records = [
        extended_record(7, 5, 12),
        extended_record(24, 20, 50),
        extended_record(3, 3, 9),
    ];
    let pack = encode_extended_pack(&records).expect("encode pack");
    assert_eq!(
        decode_extended_pack(&pack, records.len()).expect("decode pack"),
        records
    );
    const HEADER: usize = 3;
    let table_len = 2 * (records.len() + 1);
    let area_start = HEADER + table_len;
    let area_len = pack.len() - area_start;
    assert_eq!(
        u16::from_le_bytes([pack[1], pack[2]]) as usize,
        records.len()
    );
    let read_offset = |buf: &[u8], index: usize| {
        u16::from_le_bytes([buf[HEADER + index * 2], buf[HEADER + index * 2 + 1]])
    };

    // First offset must be zero.
    let mut corrupt = pack.clone();
    corrupt[3..5].copy_from_slice(&1u16.to_le_bytes());
    assert_eq!(
        decode_extended_pack(&corrupt, records.len()),
        Err(CodecError::FirstOffsetNonZero { offset: 1 })
    );

    // Offsets must be monotonic.
    let first = read_offset(&pack, 1);
    let mut corrupt = pack.clone();
    corrupt[HEADER + 4..HEADER + 6].copy_from_slice(&(first - 1).to_le_bytes());
    assert_eq!(
        decode_extended_pack(&corrupt, records.len()),
        Err(CodecError::NonMonotonicOffsets {
            index: 2,
            previous: first,
            current: first - 1,
        })
    );

    // Final offset cannot exceed the record area.
    let last_index = records.len();
    let out_of_bounds = (area_len + 1) as u16;
    let mut corrupt = pack.clone();
    corrupt[HEADER + last_index * 2..HEADER + last_index * 2 + 2]
        .copy_from_slice(&out_of_bounds.to_le_bytes());
    assert_eq!(
        decode_extended_pack(&corrupt, records.len()),
        Err(CodecError::OffsetOutOfBounds {
            index: last_index,
            offset: out_of_bounds,
            area_len,
        })
    );

    // Final offset must match the record area length exactly.
    let shorter = (area_len - 1) as u16;
    let previous = read_offset(&pack, last_index - 1);
    assert!(
        shorter >= previous,
        "last record must be longer than one byte"
    );
    let mut corrupt = pack.clone();
    corrupt[HEADER + last_index * 2..HEADER + last_index * 2 + 2]
        .copy_from_slice(&shorter.to_le_bytes());
    assert_eq!(
        decode_extended_pack(&corrupt, records.len()),
        Err(CodecError::TrailingBytes {
            expected: shorter as usize,
            found: area_len,
        })
    );

    // Record count from the header and caller must agree.
    assert_eq!(
        decode_extended_pack(&pack, records.len() + 1),
        Err(CodecError::RecordCountMismatch {
            expected: records.len() + 1,
            found: records.len(),
        })
    );
    let mut corrupt = pack.clone();
    let bad_count = records.len() as u16 + 5;
    corrupt[1..3].copy_from_slice(&bad_count.to_le_bytes());
    assert_eq!(
        decode_extended_pack(&corrupt, records.len()),
        Err(CodecError::RecordCountMismatch {
            expected: records.len(),
            found: bad_count as usize,
        })
    );
    assert_eq!(
        decode_extended_pack(&pack, 0),
        Err(CodecError::RecordCountMismatch {
            expected: 0,
            found: records.len(),
        })
    );

    // Version discriminators are checked on packs and records.
    let mut corrupt = pack.clone();
    corrupt[0] = 1;
    assert_eq!(
        decode_extended_pack(&corrupt, records.len()),
        Err(CodecError::VersionMismatch {
            expected: 2,
            found: 1,
        })
    );
    let record_bytes = encode_extended_record(&records[0]).unwrap();
    let mut corrupt_record = record_bytes.clone();
    corrupt_record[0] = 1;
    assert_eq!(
        decode_extended_record(&corrupt_record),
        Err(CodecError::VersionMismatch {
            expected: 2,
            found: 1,
        })
    );

    // Truncated pack headers and offset tables.
    for cut in 0..3 {
        let expected_found = cut;
        let expected = if cut == 0 {
            Err(CodecError::TruncatedPackHeader {
                expected: 3,
                found: 0,
            })
        } else {
            Err(CodecError::TruncatedPackHeader {
                expected: 3,
                found: expected_found,
            })
        };
        assert_eq!(
            decode_extended_pack(&pack[..cut], records.len()),
            expected,
            "header cut {cut}"
        );
    }
    let cut = area_start - 1;
    assert_eq!(
        decode_extended_pack(&pack[..cut], records.len()),
        Err(CodecError::TruncatedOffsetTable {
            record_count: records.len(),
            found: cut,
        })
    );

    // Truncated or oversized records.
    assert_eq!(
        decode_extended_record(&[]),
        Err(CodecError::TruncatedRecord {
            expected: 4,
            found: 0,
        })
    );
    assert_eq!(
        decode_extended_record(&record_bytes[..3]),
        Err(CodecError::TruncatedRecord {
            expected: 4,
            found: 3,
        })
    );
    assert_eq!(
        decode_extended_record(&record_bytes[..record_bytes.len() - 1]),
        Err(CodecError::TruncatedRecord {
            expected: record_bytes.len(),
            found: record_bytes.len() - 1,
        })
    );
    let mut longer = record_bytes.clone();
    longer.push(0);
    assert_eq!(
        decode_extended_record(&longer),
        Err(CodecError::RecordLengthMismatch {
            expected: record_bytes.len(),
            found: record_bytes.len() + 1,
        })
    );

    // A pack whose record area lost its final byte now has an out-of-bounds
    // final offset.
    let truncated_area = &pack[..pack.len() - 1];
    assert_eq!(
        decode_extended_pack(truncated_area, records.len()),
        Err(CodecError::OffsetOutOfBounds {
            index: last_index,
            offset: area_len as u16,
            area_len: area_len - 1,
        })
    );
}

#[test]
fn extended_validates_budgets_dimensions_overflow_and_board_content() {
    let mut rec = extended_record(24, 20, 72);
    rec.budget = 0;
    assert_eq!(
        encode_extended_record(&rec),
        Err(CodecError::ExtendedBudgetOutOfRange { budget: 0 })
    );
    rec.budget = 255;
    assert_eq!(
        encode_extended_record(&rec),
        Err(CodecError::ExtendedBudgetOutOfRange { budget: 255 })
    );
    rec.budget = 254;
    assert!(encode_extended_record(&rec).is_ok());

    assert_eq!(
        decode_extended_record(&[2, 1, 1, 0, 0]),
        Err(CodecError::ExtendedBudgetOutOfRange { budget: 0 })
    );
    assert_eq!(
        decode_extended_record(&[2, 1, 1, 255, 0]),
        Err(CodecError::ExtendedBudgetOutOfRange { budget: 255 })
    );
    let board = Board::parse("@s>").expect("board");
    assert_eq!(
        LevelRecord::from_board_extended(&board, 0),
        Err(CodecError::ExtendedBudgetOutOfRange { budget: 0 })
    );
    assert_eq!(
        LevelRecord::from_board_extended(&board, 255),
        Err(CodecError::ExtendedBudgetOutOfRange { budget: 255 })
    );

    let bad = LevelRecord {
        width: 0,
        height: 1,
        budget: 5,
        tiles: vec![],
    };
    assert_eq!(
        encode_extended_record(&bad),
        Err(CodecError::ExtendedWidthOutOfRange { width: 0 })
    );
    let bad = LevelRecord {
        width: 1,
        height: 0,
        budget: 5,
        tiles: vec![],
    };
    assert_eq!(
        encode_extended_record(&bad),
        Err(CodecError::ExtendedHeightOutOfRange { height: 0 })
    );
    assert_eq!(
        decode_extended_record(&[2, 0, 1, 5, 0]),
        Err(CodecError::ExtendedWidthOutOfRange { width: 0 })
    );
    assert_eq!(
        decode_extended_record(&[2, 1, 0, 5, 0]),
        Err(CodecError::ExtendedHeightOutOfRange { height: 0 })
    );

    let too_big = extended_record(31, 30, 5);
    assert_eq!(
        encode_extended_record(&too_big),
        Err(CodecError::AreaOutOfRange {
            width: 31,
            height: 30,
        })
    );
    let huge = extended_record(255, 255, 5);
    assert_eq!(
        encode_extended_record(&huge),
        Err(CodecError::AreaOutOfRange {
            width: 255,
            height: 255,
        })
    );
    assert_eq!(
        extended_record_len(31, 30),
        Err(CodecError::AreaOutOfRange {
            width: 31,
            height: 30,
        })
    );
    assert_eq!(
        decode_extended_record(&[2, 31, 30, 5]),
        Err(CodecError::AreaOutOfRange {
            width: 31,
            height: 30,
        })
    );
    assert_eq!(
        decode_extended_record(&[2, 255, 255, 5, 0]),
        Err(CodecError::AreaOutOfRange {
            width: 255,
            height: 255,
        })
    );

    let wide_board = Board {
        width: 256,
        height: 1,
        tiles: vec![],
        start: 0,
        exit: 0,
    };
    assert_eq!(
        LevelRecord::from_board_extended(&wide_board, 5),
        Err(CodecError::ExtendedWidthOutOfRange { width: 256 })
    );
    let tall_board = Board {
        width: 1,
        height: 256,
        tiles: vec![],
        start: 0,
        exit: 0,
    };
    assert_eq!(
        LevelRecord::from_board_extended(&tall_board, 5),
        Err(CodecError::ExtendedHeightOutOfRange { height: 256 })
    );
    let area_board = Board {
        width: 31,
        height: 30,
        tiles: vec![],
        start: 0,
        exit: 0,
    };
    assert_eq!(
        LevelRecord::from_board_extended(&area_board, 5),
        Err(CodecError::AreaOutOfRange {
            width: 31,
            height: 30,
        })
    );

    // Content validation: no crystal and no start are rejected.
    let no_crystal = Board {
        width: 3,
        height: 3,
        tiles: vec![
            Tile::Start,
            Tile::Exit,
            Tile::Bedrock,
            Tile::Bedrock,
            Tile::Bedrock,
            Tile::Bedrock,
            Tile::Bedrock,
            Tile::Bedrock,
            Tile::Bedrock,
        ],
        start: 0,
        exit: 1,
    };
    assert!(matches!(
        LevelRecord::from_board_extended(&no_crystal, 5),
        Err(CodecError::InvalidBoard(_))
    ));
    let no_start = Board {
        width: 3,
        height: 1,
        tiles: vec![Tile::Dirt, Tile::Exit, Tile::Sapphire],
        start: 0,
        exit: 1,
    };
    assert!(matches!(
        LevelRecord::from_board_extended(&no_start, 5),
        Err(CodecError::InvalidBoard(_))
    ));
    let record = LevelRecord {
        width: 3,
        height: 1,
        budget: 5,
        tiles: vec![Tile::Dirt, Tile::Exit, Tile::Sapphire],
    };
    assert!(matches!(
        record.to_board_extended(),
        Err(CodecError::InvalidBoard(_))
    ));

    // Overflow: 145 x 30x30 records exceed the u16 record-area offset range.
    let big_record = extended_record(30, 30, 5);
    let overflow = vec![big_record; 145];
    assert!(matches!(
        encode_extended_pack(&overflow),
        Err(CodecError::PackTooLarge { .. })
    ));

    // Overflow: record count exceeds the u16 header range.
    let tiny = extended_record(1, 1, 1);
    let too_many = vec![tiny; 65536];
    assert_eq!(
        encode_extended_pack(&too_many),
        Err(CodecError::RecordCountOverflow { count: 65536 })
    );
}
