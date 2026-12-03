use crate::scoring::{LineClearKind, ScoringEvent, SpinKind};

/// Heuristic score for a single scoring event. Higher = better.
///
/// Weights are chosen so that:
/// - Perfect clears dominate everything (flat +3500 bonus).
/// - A Full spin with lines beats the equivalent no-spin clear.
///   In particular T-Spin Double (1200) > Tetris (800).
/// - B2B and combo counters add small bonuses on top.
///
/// Numbers are loosely modeled on Tetris Guideline scoring but the intent is comparison,
/// not exact reproduction.
pub fn score_event(event: &ScoringEvent) -> u64 {
    let base: u64 = match (event.spin, event.lines) {
        (SpinKind::None, LineClearKind::Zero) => 0,
        (SpinKind::None, LineClearKind::Single) => 100,
        (SpinKind::None, LineClearKind::Double) => 300,
        (SpinKind::None, LineClearKind::Triple) => 500,
        (SpinKind::None, LineClearKind::Tetris) => 800,

        (SpinKind::Full, LineClearKind::Zero) => 400,
        (SpinKind::Full, LineClearKind::Single) => 800,
        (SpinKind::Full, LineClearKind::Double) => 1200,
        (SpinKind::Full, LineClearKind::Triple) => 1600,
        (SpinKind::Full, LineClearKind::Tetris) => 2000,

        (SpinKind::Mini, LineClearKind::Zero) => 100,
        (SpinKind::Mini, LineClearKind::Single) => 200,
        (SpinKind::Mini, LineClearKind::Double) => 400,
        (SpinKind::Mini, LineClearKind::Triple) => 800,
        (SpinKind::Mini, LineClearKind::Tetris) => 1200,
    };

    let b2b_bonus = if event.back_to_back > 1 { base / 2 } else { 0 };
    let combo_bonus = event.combo.saturating_sub(1) as u64 * 50;
    let pc_bonus = if event.perfect_clear { 3500 } else { 0 };

    base + b2b_bonus + combo_bonus + pc_bonus
}

/// Heuristic score for a sequence of events — simple sum of per-event scores.
pub fn score_sequence(events: &[ScoringEvent]) -> u64 {
    events.iter().map(score_event).sum()
}
