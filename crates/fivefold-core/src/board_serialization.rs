use serde::{Deserialize, Serialize};

use crate::board::Board;
use crate::coord::{Cell, Color, Coord};
use crate::error::CoreError;
use crate::profile::{RuleProfile, RuleProfileId, WinRule};
use crate::zobrist::ZOBRIST;

const SNAPSHOT_MAGIC: &[u8; 4] = b"FF01";

/// Compact binary wire snapshot of a `Board` with deterministic FNV-1a integrity guard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BinaryBoardSnapshot {
    pub profile_id: RuleProfileId,
    pub board_size: u8,
    pub payload_hex: String,
    pub zobrist_hex: String,
}

/// Encodes `board` into a compact, checksummed binary packet represented as uppercase hex.
/// Format:
/// `[0..4]` magic `"FF01"`
/// `[4]` board_size
/// `[5]` profile tag (`u8`)
/// `[6..8]` stone_count (`u16` LE)
/// `[8..]` `stone_count` packed records of 2 bytes: `(row, (col << 1) | color_bit)`
/// `[tail 4 bytes]` FNV-1a 32-bit checksum over header + stone records.
pub fn encode_board_binary(board: &Board, profile: &RuleProfile) -> BinaryBoardSnapshot {
    let n = board.size();
    let mut buf = Vec::with_capacity(16 + board.stone_count() * 2);
    buf.extend_from_slice(SNAPSHOT_MAGIC);
    buf.push(n);
    buf.push(profile_id_to_u8(profile.id));

    let mut stones = Vec::with_capacity(board.stone_count());
    for r in 0..n {
        for c in 0..n {
            let coord = Coord::new(r, c);
            if let Cell::Stone(color) = board.get(coord) {
                stones.push((coord, color));
            }
        }
    }
    let cnt_le = (stones.len() as u16).to_le_bytes();
    buf.extend_from_slice(&cnt_le);

    for (coord, color) in stones {
        buf.push(coord.row);
        let c_bit = if color == Color::Black { 0u8 } else { 1u8 };
        buf.push((coord.col << 1) | c_bit);
    }

    let csum = fnv1a_32(&buf);
    buf.extend_from_slice(&csum.to_le_bytes());

    let payload_hex = to_hex(&buf);
    let zh = ZOBRIST.hash_board(board, None, profile.id).to_hex();

    BinaryBoardSnapshot {
        profile_id: profile.id,
        board_size: n,
        payload_hex,
        zobrist_hex: zh,
    }
}

/// Decodes a `payload_hex` created by `encode_board_binary`, strictly validating header,
/// checksum, bounds, and duplicate coordinates.
pub fn decode_board_binary(payload_hex: &str) -> Result<(Board, RuleProfile), CoreError> {
    let bytes = from_hex(payload_hex)?;
    if bytes.len() < 12 {
        return Err(CoreError::RecordParse(
            "binary snapshot truncated below 12-byte header+checksum".to_string(),
        ));
    }
    if &bytes[0..4] != SNAPSHOT_MAGIC {
        return Err(CoreError::RecordParse("invalid binary snapshot magic".to_string()));
    }
    let body_end = bytes.len() - 4;
    let expected_csum = u32::from_le_bytes([
        bytes[body_end],
        bytes[body_end + 1],
        bytes[body_end + 2],
        bytes[body_end + 3],
    ]);
    let actual_csum = fnv1a_32(&bytes[0..body_end]);
    if actual_csum != expected_csum {
        return Err(CoreError::RecordParse(format!(
            "binary snapshot checksum mismatch: expected {expected_csum:#010x}, got {actual_csum:#010x}"
        )));
    }

    let size = bytes[4];
    let pid = u8_to_profile_id(bytes[5])?;
    let profile = RuleProfile::from_id(pid);
    if profile.board_size != size {
        return Err(CoreError::InconsistentPosition(format!(
            "snapshot board_size {size} does not match profile {}",
            profile.board_size
        )));
    }
    let cnt = u16::from_le_bytes([bytes[6], bytes[7]]) as usize;
    if body_end != 8 + cnt * 2 {
        return Err(CoreError::RecordParse(format!(
            "binary snapshot length mismatch for {cnt} stones"
        )));
    }

    let mut board = Board::for_profile(&profile)?;
    for i in 0..cnt {
        let r = bytes[8 + i * 2];
        let packed = bytes[8 + i * 2 + 1];
        let c = packed >> 1;
        let color = if (packed & 1) == 0 {
            Color::Black
        } else {
            Color::White
        };
        let coord = Coord::checked(i16::from(r), i16::from(c), size)?;
        board.place_stone(coord, color)?;
    }

    let _ = WinRule::FiveOrMore;
    Ok((board, profile))
}

fn fnv1a_32(data: &[u8]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for &b in data {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

fn from_hex(s: &str) -> Result<Vec<u8>, CoreError> {
    let trimmed = s.trim();
    if trimmed.len() % 2 != 0 {
        return Err(CoreError::RecordParse("odd-length hex string".to_string()));
    }
    let mut out = Vec::with_capacity(trimmed.len() / 2);
    let raw = trimmed.as_bytes();
    for pair in raw.chunks_exact(2) {
        let hi = hex_nibble(pair[0])?;
        let lo = hex_nibble(pair[1])?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> Result<u8, CoreError> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(CoreError::RecordParse(format!(
            "invalid hex byte '{}'",
            b as char
        ))),
    }
}

fn profile_id_to_u8(id: RuleProfileId) -> u8 {
    match id {
        RuleProfileId::Freestyle15 => 1,
        RuleProfileId::StandardSwap2 => 2,
        RuleProfileId::RenjuRifDirect => 3,
        RuleProfileId::RenjuRifSoosyrv8 => 4,
        RuleProfileId::SmallFreestyle5 => 5,
        RuleProfileId::SmallFreestyle7 => 6,
        RuleProfileId::SmallFreestyle9 => 7,
        RuleProfileId::SmallExact5_9 => 8,
    }
}

fn u8_to_profile_id(v: u8) -> Result<RuleProfileId, CoreError> {
    match v {
        1 => Ok(RuleProfileId::Freestyle15),
        2 => Ok(RuleProfileId::StandardSwap2),
        3 => Ok(RuleProfileId::RenjuRifDirect),
        4 => Ok(RuleProfileId::RenjuRifSoosyrv8),
        5 => Ok(RuleProfileId::SmallFreestyle5),
        6 => Ok(RuleProfileId::SmallFreestyle7),
        7 => Ok(RuleProfileId::SmallFreestyle9),
        8 => Ok(RuleProfileId::SmallExact5_9),
        other => Err(CoreError::UnknownProfile(format!("binary tag {other}"))),
    }
}
