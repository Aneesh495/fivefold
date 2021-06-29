use crate::coord::Coord;
use crate::error::CoreError;
use crate::opening::Action;
use crate::profile::RuleProfile;
use crate::record::FivefoldRecord;

/// Parses a Gomocup `.psq` move sequence with explicit profile binding.
///
/// Format: optional header lines, followed by `col,row,time_ms` (1-indexed) or `x,y` lines,
/// terminated by `-1` or EOF. Because `.psq` lacks explicit opening protocol tags, callers must
/// supply `profile_slug` explicitly; passing `None` returns `CoreError::MissingOpeningPhase`.
pub fn parse_psq_with_profile(
    record_id: &str,
    psq: &str,
    profile_slug: Option<&str>,
) -> Result<FivefoldRecord, CoreError> {
    let slug = profile_slug.ok_or(CoreError::MissingOpeningPhase)?;
    let profile = RuleProfile::from_slug(slug)?;
    let n = profile.board_size;

    let mut actions = Vec::new();
    for (line_idx, raw) in psq.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        if line.starts_with("-1") || line.eq_ignore_ascii_case("END") {
            break;
        }
        // Skip Piskvork header line like "Piskvork 15x15, 1:1, 0"
        if line_idx == 0 && (line.contains("Piskvork") || line.contains('x')) {
            continue;
        }
        let parts: Vec<&str> = line.split(',').map(|s| s.trim()).collect();
        if parts.len() < 2 {
            return Err(CoreError::RecordParse(format!(
                "invalid PSQ coordinate line {}: '{}'",
                line_idx + 1,
                line
            )));
        }
        let x: i16 = parts[0].parse().map_err(|_| {
            CoreError::RecordParse(format!("invalid PSQ x coordinate '{}'", parts[0]))
        })?;
        let y: i16 = parts[1].parse().map_err(|_| {
            CoreError::RecordParse(format!("invalid PSQ y coordinate '{}'", parts[1]))
        })?;
        if x < 1 || y < 1 || x > i16::from(n) || y > i16::from(n) {
            return Err(CoreError::OutOfBounds {
                coord: (y - 1, x - 1),
                board_size: n,
            });
        }
        let coord = Coord::new((y - 1) as u8, (x - 1) as u8);
        actions.push(Action::PlaceStone { coord });
    }

    let opening_phase = match profile.opening_protocol {
        crate::profile::OpeningProtocol::Free => "free",
        crate::profile::OpeningProtocol::Swap2 => "swap2",
        crate::profile::OpeningProtocol::Soosyrv8 => "soosyrv8",
    }
    .to_string();

    Ok(FivefoldRecord {
        schema_version: "fivefold-record-v1".to_string(),
        record_id: record_id.to_string(),
        profile_slug: profile.slug,
        profile_version: profile.version,
        opening_phase,
        board_size: n,
        initial_stones: Vec::new(),
        actions,
        allow_foul_loss: false,
        expected_outcome: None,
        source_note: "Imported from PSQ".to_string(),
    })
}

/// Exports stone placement actions in a `FivefoldRecord` to `.psq` text format.
pub fn export_psq(record: &FivefoldRecord) -> String {
    let mut out = format!("Piskvork {}x{}, 0:0, 0\n", record.board_size, record.board_size);
    for action in &record.actions {
        if let Action::PlaceStone { coord } = action {
            out.push_str(&format!("{},{},0\n", coord.col + 1, coord.row + 1));
        }
    }
    out.push_str("-1\n");
    out
}
