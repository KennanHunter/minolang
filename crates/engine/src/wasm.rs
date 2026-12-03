use crate::board::pattern::parse_board_rows;
use crate::board::{ActivePieceState, BoardCell, ReadBoard};
use crate::events::{GameEvent, InputEvent, MovementEvent, OutputEvent, RecordedEvent};
use crate::game_state::search::{
    Placement, ScoreTreeConfig, legal_placements, score_tree, shortest_path_to,
};
use crate::game_state::{GameCore, GameSession};
use crate::piece::Piece;
use crate::rotation::Orientation;
use crate::scoring::{LastAction, LineClearKind, ScoringEvent, SpinKind};
use base64::Engine;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = performance, js_name = now)]
    fn performance_now() -> f64;
}

/// Microseconds elapsed since `start_ms` (a `performance.now()` value).
fn now_us(start_ms: f64) -> u128 {
    ((performance_now() - start_ms) * 1000.0) as u128
}

#[derive(serde::Serialize)]
struct WasmPlacement {
    ts_ms: f64,
    piece: u8,
    is_hold: bool,
    orientation: Option<u8>,
    x: Option<i32>,
    y: Option<i32>,
    lines_cleared: u32,
    spin: &'static str,
    perfect_clear: bool,
    combo: u32,
    back_to_back: u32,
    label: Option<String>,
}

#[derive(serde::Serialize)]
struct WasmHandling {
    das: u16,
    arr: u16,
    dcd: u16,
    sdf: u16,
}

#[derive(serde::Serialize)]
struct WasmScoringEvent {
    piece: u8,
    spin: &'static str,
    lines: &'static str,
    lines_cleared: u32,
    perfect_clear: bool,
    combo: u32,
    back_to_back: u32,
    label: Option<String>,
}

fn spin_str(spin: SpinKind) -> &'static str {
    match spin {
        SpinKind::None => "none",
        SpinKind::Mini => "mini",
        SpinKind::Full => "full",
    }
}

fn lines_str(lines: LineClearKind) -> &'static str {
    match lines {
        LineClearKind::Zero => "zero",
        LineClearKind::Single => "single",
        LineClearKind::Double => "double",
        LineClearKind::Triple => "triple",
        LineClearKind::Tetris => "tetris",
    }
}

fn line_word(lines: LineClearKind) -> Option<&'static str> {
    match lines {
        LineClearKind::Zero => None,
        LineClearKind::Single => Some("Single"),
        LineClearKind::Double => Some("Double"),
        LineClearKind::Triple => Some("Triple"),
        LineClearKind::Tetris => Some("Tetris"),
    }
}

fn format_label(piece: Piece, spin: SpinKind, lines: LineClearKind, pc: bool) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    match (spin, lines) {
        (SpinKind::None, LineClearKind::Zero) => {}
        (SpinKind::None, LineClearKind::Tetris) => parts.push("Tetris".to_owned()),
        (SpinKind::None, kind) => {
            if let Some(word) = line_word(kind) {
                parts.push(word.to_owned());
            }
        }
        (spin, kind) => {
            let prefix = if piece == Piece::T {
                "T-Spin"
            } else {
                match piece {
                    Piece::I => "I-Spin",
                    Piece::O => "O-Spin",
                    Piece::T => "T-Spin",
                    Piece::S => "S-Spin",
                    Piece::Z => "Z-Spin",
                    Piece::J => "J-Spin",
                    Piece::L => "L-Spin",
                }
            };
            let mini = if spin == SpinKind::Mini { " Mini" } else { "" };
            match kind {
                LineClearKind::Zero => parts.push(format!("{prefix}{mini}")),
                _ => {
                    let word = line_word(kind).unwrap_or("");
                    parts.push(format!("{prefix}{mini} {word}"));
                }
            }
        }
    }
    if pc {
        parts.push("Perfect Clear".to_owned());
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" · "))
    }
}

fn scoring_to_wasm(ev: &ScoringEvent) -> WasmScoringEvent {
    WasmScoringEvent {
        piece: piece_to_byte(ev.piece),
        spin: spin_str(ev.spin),
        lines: lines_str(ev.lines),
        lines_cleared: ev.lines.count(),
        perfect_clear: ev.perfect_clear,
        combo: ev.combo,
        back_to_back: ev.back_to_back,
        label: format_label(ev.piece, ev.spin, ev.lines, ev.perfect_clear),
    }
}

#[derive(serde::Serialize)]
struct WasmInput {
    ts_ms: f64,
    kind: &'static str,
}

#[derive(serde::Serialize)]
struct WasmLegalPlacement {
    piece: u8,
    orientation: u8,
    x: i32,
    y: i32,
}

fn compute_entries(
    events: &[(u128, u8, RecordedEvent)],
    local_discriminant: u8,
) -> (Vec<WasmPlacement>, Vec<WasmInput>) {
    let mut placements: Vec<WasmPlacement> = Vec::new();
    let mut inputs: Vec<WasmInput> = Vec::new();
    let mut core = GameCore::new();

    for (ts_us, disc, event) in events {
        if *disc != local_discriminant {
            continue;
        }
        tracing::debug!("Computing effects for replay event: {event:?}");

        let ts_ms = *ts_us as f64 / 1000.0;
        match event {
            RecordedEvent::OutputEvent(OutputEvent::PieceSpawn(piece)) => {
                if core.active_piece().is_none() {
                    core.spawn(*piece);
                }
            }
            RecordedEvent::Input(InputEvent::Movement(MovementEvent::SwapHold)) => {
                let piece = core
                    .active_piece()
                    .map(|s| piece_to_byte(s.piece))
                    .unwrap_or(0);
                placements.push(WasmPlacement {
                    ts_ms,
                    piece,
                    is_hold: true,
                    orientation: None,
                    x: None,
                    y: None,
                    lines_cleared: 0,
                    spin: "none",
                    perfect_clear: false,
                    combo: core.combo(),
                    back_to_back: core.back_to_back(),
                    label: None,
                });

                inputs.push(WasmInput {
                    ts_ms,
                    kind: "hold",
                });

                core.apply_input(&InputEvent::Movement(MovementEvent::SwapHold));
            }
            RecordedEvent::Input(InputEvent::Movement(MovementEvent::HardDrop)) => {
                let (piece, orientation, x, y) = capture_drop_state(&core);
                let lines = core
                    .apply_input(&InputEvent::Movement(MovementEvent::HardDrop))
                    .unwrap_or(0);

                inputs.push(WasmInput {
                    ts_ms,
                    kind: "hard_drop",
                });

                let scoring = core.last_scoring();
                placements.push(WasmPlacement {
                    ts_ms,
                    piece,
                    is_hold: false,
                    orientation,
                    x,
                    y,
                    lines_cleared: lines,
                    spin: scoring.map(|s| spin_str(s.spin)).unwrap_or("none"),
                    perfect_clear: scoring.map(|s| s.perfect_clear).unwrap_or(false),
                    combo: core.combo(),
                    back_to_back: core.back_to_back(),
                    label: scoring
                        .and_then(|s| format_label(s.piece, s.spin, s.lines, s.perfect_clear)),
                });
            }
            RecordedEvent::Input(InputEvent::GameEvent(GameEvent::GravityPlace)) => {
                let (piece, orientation, x, y) = capture_drop_state(&core);
                let lines = core
                    .apply_input(&InputEvent::GameEvent(GameEvent::GravityPlace))
                    .unwrap_or(0);
                let scoring = core.last_scoring();
                placements.push(WasmPlacement {
                    ts_ms,
                    piece,
                    is_hold: false,
                    orientation,
                    x,
                    y,
                    lines_cleared: lines,
                    spin: scoring.map(|s| spin_str(s.spin)).unwrap_or("none"),
                    perfect_clear: scoring.map(|s| s.perfect_clear).unwrap_or(false),
                    combo: core.combo(),
                    back_to_back: core.back_to_back(),
                    label: scoring
                        .and_then(|s| format_label(s.piece, s.spin, s.lines, s.perfect_clear)),
                });
            }
            RecordedEvent::Input(InputEvent::GameEvent(GameEvent::GravityDown)) => {
                core.apply_input(&InputEvent::GameEvent(GameEvent::GravityDown));
            }
            RecordedEvent::Input(input) => {
                let kind = match input {
                    InputEvent::Movement(MovementEvent::Left) => "left",
                    InputEvent::Movement(MovementEvent::Right) => "right",
                    InputEvent::Movement(MovementEvent::DasLeft) => "das_left",
                    InputEvent::Movement(MovementEvent::DasRight) => "das_right",
                    InputEvent::Movement(MovementEvent::Clockwise) => "cw",
                    InputEvent::Movement(MovementEvent::Counterclockwise) => "ccw",
                    InputEvent::Movement(MovementEvent::Invert) => "invert",
                    InputEvent::Movement(MovementEvent::SoftDrop) => "soft_drop",

                    _ => continue,
                };
                inputs.push(WasmInput { ts_ms, kind });
                core.apply_input(input);
            }
            _ => {}
        }
    }

    (placements, inputs)
}

fn capture_drop_state(core: &GameCore) -> (u8, Option<u8>, Option<i32>, Option<i32>) {
    match core.active_piece() {
        None => (0, None, None, None),
        Some(s) => {
            let piece = piece_to_byte(s.piece);
            let orientation = Some(s.orientation as u8);
            let x = Some(s.x);
            let y = core.ghost_y();
            (piece, orientation, x, y)
        }
    }
}

#[wasm_bindgen]
pub struct GameState {
    inner: GameSession,
    /// `performance.now()` captured at session creation; used to compute elapsed time for event recording.
    start_ms: f64,
    /// Stored only for replay sessions so `seek_to_ms` can rebuild without re-parsing.
    raw_events: Vec<(u128, u8, RecordedEvent)>,
    placements: Vec<WasmPlacement>,
    inputs: Vec<WasmInput>,
    /// Per-cell suggestion overlay, row-major top-left (same layout as
    /// `board_bytes` output). Each byte is a piece index 0..7 (0 = no
    /// suggestion for that cell). OR-ed into the upper 3 bits of the
    /// board_bytes output so the renderer can paint edge-gradient hints.
    /// Purely a UI hint; not part of game state, never serialized.
    suggestions: Vec<u8>,
}

#[cfg(target_arch = "wasm32")]
fn setup_wasm_logging() {
    use tracing_subscriber::layer::SubscriberExt;
    use tracing_subscriber::registry::Registry;
    use tracing_wasm::{WASMLayer, WASMLayerConfig};

    console_error_panic_hook::set_once();

    match tracing::subscriber::set_global_default(
        Registry::default().with(WASMLayer::new(WASMLayerConfig::default())),
    ) {
        Ok(_) => {}
        Err(err) => {
            tracing::warn!(
                "We've already registered the global default or something like that idk fuck you: {err}"
            )
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn setup_wasm_logging() {}

/// Compose a 240-byte board snapshot (settled cells + ghost + active piece)
/// from a `GameCore`. Shared by `board_bytes()` (local) and `board_bytes_for()`
/// (remote peer).
fn compose_board_bytes(core: &GameCore) -> Vec<u8> {
    let board = core.board();
    let mut out = vec![0u8; 240];

    for row in 0..24usize {
        for col in 0..10usize {
            let board_y = 23 - row;
            if let Ok(cell) = board.read_cell(col, board_y) {
                out[row * 10 + col] = board_cell_to_byte(cell);
            }
        }
    }

    if let Some(state) = core.active_piece() {
        let cells = state.cells();
        let piece_byte = piece_to_byte(state.piece);

        let ghost_y = core.ghost_y().unwrap_or(state.y);

        if ghost_y < state.y {
            let ghost_byte = piece_byte + 8;
            for (dx, dy) in cells {
                let bx = state.x + dx;
                let by = ghost_y + dy;
                if by >= 0 && (by as usize) < 24 && bx >= 0 && (bx as usize) < 10 {
                    let idx = (23 - by as usize) * 10 + bx as usize;
                    if out[idx] == 0 {
                        out[idx] = ghost_byte;
                    }
                }
            }
        }

        for (dx, dy) in cells {
            let bx = state.x + dx;
            let by = state.y + dy;
            if by >= 0 && (by as usize) < 24 && bx >= 0 && (bx as usize) < 10 {
                out[(23 - by as usize) * 10 + bx as usize] = piece_byte;
            }
        }
    }

    out
}

#[wasm_bindgen]
impl GameState {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::new_with_discriminant(0)
    }

    /// Create a live session tagging local inputs with the given discriminant.
    /// Zen passes `0`; multiplayer passes the seat handed out by the server.
    pub fn new_with_discriminant(discriminant: u8) -> Self {
        setup_wasm_logging();

        tracing::info!(discriminant, "Built GameState");

        GameState {
            inner: GameSession::new_live(discriminant),
            start_ms: performance_now(),
            raw_events: Vec::new(),
            placements: Vec::new(),
            inputs: Vec::new(),
            suggestions: vec![0u8; 240],
        }
    }

    /// Create a `GameState` seeded for a lesson: a prefilled board pattern
    /// and a scripted piece queue. `rows` uses the same alphabet as the
    /// `create_board!` macro (`.`/`+` empty, `x` garbage, `i/o/t/s/z/j/l`
    /// pieces; case-insensitive), top-to-bottom. `sequence` bytes use the
    /// same piece encoding as `board_bytes` (1=I..7=L); invalid bytes are
    /// silently dropped.
    ///
    /// Throws if the pattern fails to parse.
    pub fn new_lesson(rows: Vec<String>, sequence: Vec<u8>) -> Result<GameState, JsValue> {
        setup_wasm_logging();

        let refs: Vec<&str> = rows.iter().map(|s| s.as_str()).collect();
        let board = parse_board_rows(&refs)
            .map_err(|e| JsValue::from_str(&format!("invalid board pattern: {e}")))?;
        let pieces: Vec<Piece> = sequence.into_iter().filter_map(byte_to_piece).collect();

        Ok(GameState {
            inner: GameSession::new_lesson(board, pieces),
            start_ms: performance_now(),
            raw_events: Vec::new(),
            placements: Vec::new(),
            inputs: Vec::new(),
            suggestions: vec![0u8; 240],
        })
    }

    /// Create a `GameState` that replays a recorded event log (base64-encoded bincode blob).
    /// `local_discriminant` selects whose events drive the "local" board (typically the
    /// uploader's own seat; `0` for zen replays). Pre-computes placements and inputs
    /// for the sidebar filtered to that discriminant.
    pub fn from_replay(event_log: &str, local_discriminant: u8) -> GameState {
        setup_wasm_logging();

        let bytes = base64::engine::general_purpose::STANDARD
            .decode(event_log)
            .expect("invalid base64");
        let events: Vec<(u128, u8, RecordedEvent)> =
            bincode::deserialize(&bytes).expect("invalid event log");
        let (placements, inputs) = compute_entries(&events, local_discriminant);
        let raw_events = events.clone();

        GameState {
            inner: GameSession::from_replay(events, local_discriminant),
            start_ms: performance_now(),
            raw_events,
            placements,
            inputs,
            suggestions: vec![0u8; 240],
        }
    }

    /// Fork the current session at `event_index`: re-simulate to that point and then
    /// switch to live input. `parent_replay_id` (optional) is recorded in the child's
    /// event log so the fork can link back to the uploaded parent.
    /// Returns a new `GameState` in live mode with `branch_event_index` set.
    pub fn fork_at(&self, event_index: u32, parent_replay_id: Option<String>) -> GameState {
        let inner = self.inner.fork_at(event_index, parent_replay_id);
        // Preserved parent events keep their original timestamps (running up to the
        // fork point). Offset start_ms so that now_us(start_ms) at the moment of the
        // fork equals that last preserved timestamp — otherwise new inputs would be
        // recorded near t=0 and land *before* the preserved events in the log,
        // corrupting playback order.
        let resume_ts_us = inner.events().last().map(|(t, _, _)| *t).unwrap_or(0);
        let start_ms = performance_now() - (resume_ts_us as f64 / 1000.0);
        GameState {
            inner,
            start_ms,
            raw_events: Vec::new(),
            placements: Vec::new(),
            inputs: Vec::new(),
            suggestions: vec![0u8; 240],
        }
    }

    /// In-place rewind of a live session: truncate the event log to `event_count` and
    /// re-simulate core state. Unlike `fork_at` this does not record a new Fork marker
    /// or reset `branch_event_index`. No-op on replay sessions.
    pub fn rewind_to(&mut self, event_count: u32) {
        self.inner.rewind_to(event_count);
    }

    /// Seek to `target_ms` game-time by rebuilding the session from stored events.
    /// No-op on non-replay sessions.
    pub fn seek_to_ms(&mut self, target_ms: f64) {
        if self.raw_events.is_empty() {
            return;
        }
        let local_disc = self.inner.local_discriminant;
        self.inner = GameSession::from_replay(self.raw_events.clone(), local_disc);
        self.inner.advance_replay_to_ms(target_ms);
    }

    /// The event index where this session was forked from its parent, or `u32::MAX` if
    /// this is not a branch.
    pub fn branch_event_index(&self) -> u32 {
        self.inner.branch_event_index.unwrap_or(u32::MAX)
    }

    /// Advance the replay by one event. Returns `true` when all events are exhausted.
    pub fn advance_replay(&mut self) -> bool {
        self.inner.advance_replay()
    }

    /// Advance the replay until all events up to `game_ms` milliseconds (game time from
    /// the first event) have been processed. Returns `true` when exhausted.
    pub fn advance_replay_to_ms(&mut self, game_ms: f64) -> bool {
        self.inner.advance_replay_to_ms(game_ms)
    }

    pub fn spawn_piece(&mut self) {
        self.inner.spawn_next_piece(now_us(self.start_ms));
    }

    pub fn handle_movement(&mut self, event: u8) {
        let mv = match event {
            0 => MovementEvent::Left,
            1 => MovementEvent::Right,
            2 => MovementEvent::DasLeft,
            3 => MovementEvent::DasRight,
            4 => MovementEvent::Clockwise,
            5 => MovementEvent::Counterclockwise,
            6 => MovementEvent::Invert,
            7 => MovementEvent::SwapHold,
            8 => MovementEvent::SoftDrop,
            9 => MovementEvent::HardDrop,
            _ => return,
        };
        self.inner
            .handle_input(now_us(self.start_ms), InputEvent::Movement(mv));
    }

    pub fn handle_game_event(&mut self, event: u8) {
        let ge = match event {
            0 => GameEvent::GravityDown,
            1 => GameEvent::GravityPlace,
            _ => return,
        };
        self.inner
            .handle_input(now_us(self.start_ms), InputEvent::GameEvent(ge));
    }

    /// Accept a remote peer's event: decode the base64 bincode blob and
    /// back-insert it into the session's log (sorted by timestamp) while
    /// applying it to the matching remote core. `ts_us` is microseconds since
    /// game start on the sender's clock.
    pub fn handle_remote_event(&mut self, discriminant: u8, ts_us: u64, event_bincode: &str) {
        let bytes = match base64::engine::general_purpose::STANDARD.decode(event_bincode) {
            Ok(b) => b,
            Err(err) => {
                tracing::warn!(%err, "handle_remote_event: invalid base64");
                return;
            }
        };
        let event: RecordedEvent = match bincode::deserialize(&bytes) {
            Ok(e) => e,
            Err(err) => {
                tracing::warn!(%err, "handle_remote_event: invalid bincode");
                return;
            }
        };
        self.inner
            .record_remote_event(ts_us as u128, discriminant, event);
    }

    /// Returns 240 bytes (10 cols × 24 rows), row-major from top-left.
    /// Active piece cells are overlaid on top of settled board cells.
    /// Ghost cells are piece_byte + 8.
    /// Content encoding (lower 5 bits): 0=empty, 1=I, 2=O, 3=T, 4=S, 5=Z,
    /// 6=J, 7=L, 8=garbage, 9..16=dimmed variants.
    /// Suggestion overlay (upper 3 bits, set via `set_suggestion` /
    /// `suggest_piece_placement`): 0=none, 1..7=piece hint colour rendered
    /// as an edge gradient by the renderer.
    pub fn board_bytes(&self) -> Vec<u8> {
        let mut out = compose_board_bytes(self.inner.local_core());
        for (i, byte) in out.iter_mut().enumerate() {
            let sugg = self.suggestions[i] & 0x07;
            *byte |= sugg << 5;
        }
        out
    }

    /// Clear every cell in the suggestion overlay.
    pub fn clear_suggestions(&mut self) {
        for b in self.suggestions.iter_mut() {
            *b = 0;
        }
    }

    /// Set a single cell hint. `piece` is 0..7 (0 clears that cell, 1..7 =
    /// I/O/T/S/Z/J/L). Coordinates use the same convention as active-piece
    /// state: (0,0) is bottom-left. Out-of-bounds calls are ignored.
    pub fn set_suggestion(&mut self, x: i32, y: i32, piece: u8) {
        if !(0..10).contains(&x) || !(0..24).contains(&y) {
            return;
        }
        let idx = (23 - y as usize) * 10 + x as usize;
        self.suggestions[idx] = piece & 0x07;
    }

    /// Mark the four cells that `piece_byte` at `orientation` / (x, y)
    /// would occupy. Handy for "the L should go here" hints. Uses the same
    /// orientation encoding as `shortest_path_bytes` (0=N, 1=E, 2=S, 3=W).
    /// Silently ignores invalid piece/orientation bytes and out-of-bounds
    /// cells.
    pub fn suggest_piece_placement(
        &mut self,
        piece_byte: u8,
        orientation: u8,
        x: i32,
        y: i32,
    ) {
        let Some(piece) = byte_to_piece(piece_byte) else {
            return;
        };
        let Some(orient) = byte_to_orientation(orientation) else {
            return;
        };
        for (dx, dy) in piece.cells(orient) {
            let bx = x + dx;
            let by = y + dy;
            if (0..10).contains(&bx) && (0..24).contains(&by) {
                let idx = (23 - by as usize) * 10 + bx as usize;
                self.suggestions[idx] = piece_byte & 0x07;
            }
        }
    }

    /// Same encoding as `board_bytes` but for the remote peer at `discriminant`.
    /// Returns 240 zero bytes if that peer hasn't sent a `GameInitInfo` yet
    /// (so the OpponentBoard renders empty rather than throwing).
    pub fn board_bytes_for(&self, discriminant: u8) -> Vec<u8> {
        match self.inner.remote_core(discriminant) {
            Some(core) => compose_board_bytes(core),
            None => vec![0u8; 240],
        }
    }

    /// Extract per-event bincode blobs for events tagged with the local
    /// discriminant whose raw log index is `>= cursor`. Returns a JSON array
    /// of `{ ts_us, event_bincode, index }` objects. Callers advance the
    /// cursor to `event_count()` after processing.
    pub fn drain_local_events_since(&self, cursor: u32) -> String {
        let local_disc = self.inner.local_discriminant;
        let out: Vec<_> = self
            .inner
            .events()
            .iter()
            .enumerate()
            .skip(cursor as usize)
            .filter(|(_, (_, d, _))| *d == local_disc)
            .map(|(i, (t, _, e))| {
                let bytes = bincode::serialize(e).expect("bincode encode");
                let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
                serde_json::json!({
                    "ts_us": *t as u64,
                    "event_bincode": b64,
                    "index": i as u32,
                })
            })
            .collect();
        serde_json::to_string(&out).expect("json encode")
    }

    pub fn active_piece_orientation(&self) -> i32 {
        self.inner
            .local_core()
            .active_piece()
            .map(|s| s.orientation as i32)
            .unwrap_or(-1)
    }

    pub fn active_piece_x(&self) -> i32 {
        self.inner.local_core().active_piece().map(|s| s.x).unwrap_or(-1)
    }

    pub fn active_piece_y(&self) -> i32 {
        self.inner.local_core().active_piece().map(|s| s.y).unwrap_or(-1)
    }

    pub fn active_piece_type(&self) -> i32 {
        self.inner
            .local_core()
            .active_piece()
            .map(|s| piece_to_byte(s.piece) as i32)
            .unwrap_or(-1)
    }

    pub fn held_piece_type(&self) -> i32 {
        self.inner
            .local_core()
            .held_piece()
            .map(|p| piece_to_byte(p) as i32)
            .unwrap_or(-1)
    }

    pub fn total_lines_cleared(&self) -> u32 {
        self.inner.total_lines_cleared()
    }

    pub fn combo(&self) -> u32 {
        self.inner.combo()
    }

    pub fn back_to_back(&self) -> u32 {
        self.inner.back_to_back()
    }

    /// JSON serialization of the most recent scoring event, or `"null"` if none.
    pub fn last_scoring_json(&self) -> String {
        match self.inner.last_scoring_event() {
            Some(ev) => serde_json::to_string(&scoring_to_wasm(ev)).expect("serialization failed"),
            None => "null".to_owned(),
        }
    }

    /// Record the current handling settings into the event log. No-op on replay sessions.
    pub fn set_handling(&mut self, das: u16, arr: u16, dcd: u16, sdf: u16) {
        let t = now_us(self.start_ms);
        self.inner.record_handling(t, das, arr, dcd, sdf);
    }

    /// JSON of the most recent `ConfigEvent::Handling` in the event log (live or replay),
    /// or `"null"` if none was recorded.
    pub fn handling_json(&self) -> String {
        match self.inner.recorded_handling() {
            Some((das, arr, dcd, sdf)) => {
                serde_json::to_string(&WasmHandling { das, arr, dcd, sdf })
                    .expect("serialization failed")
            }
            None => "null".to_owned(),
        }
    }

    pub fn is_piece_grounded(&self) -> bool {
        self.inner.local_core().is_piece_grounded()
    }

    pub fn is_next_piece_spawnable(&self) -> bool {
        self.inner.is_next_piece_spawnable()
    }

    pub fn export_event_log(&self) -> String {
        self.inner.export_event_log()
    }

    pub fn queue_bytes(&self, count: usize) -> Vec<u8> {
        self.inner
            .peek_queue()
            .take(count)
            .map(|p| piece_to_byte(*p))
            .collect()
    }

    /// Total duration of the replay in milliseconds.
    pub fn replay_duration_ms(&self) -> f64 {
        self.inner.replay_duration_ms()
    }

    /// JSON array of all WasmPlacement objects (pre-computed at load time).
    pub fn all_placements_json(&self) -> String {
        serde_json::to_string(&self.placements).expect("serialization failed")
    }

    /// JSON array of all WasmInput objects (pre-computed at load time).
    pub fn all_inputs_json(&self) -> String {
        serde_json::to_string(&self.inputs).expect("serialization failed")
    }

    /// JSON array of every `Fork` marker in the current session's event log.
    /// Each entry is `{ts_ms, at_index, parent_replay_id}` and comes in chronological
    /// order — the earliest fork (root ancestor) is first.
    /// Reads from `raw_events` (replay path) if populated, otherwise from the live
    /// session's own recorded events (so hypothetical mode also sees its own fork).
    pub fn all_forks_json(&self) -> String {
        #[derive(serde::Serialize)]
        struct WasmForkOut<'a> {
            ts_ms: f64,
            at_index: u32,
            parent_replay_id: Option<&'a str>,
        }
        let source: &[(u128, u8, RecordedEvent)] = if self.raw_events.is_empty() {
            self.inner.events()
        } else {
            &self.raw_events
        };
        let forks: Vec<WasmForkOut> = source
            .iter()
            .filter_map(|(ts_us, _, e)| match e {
                RecordedEvent::Fork {
                    at_index,
                    parent_replay_id,
                } => Some(WasmForkOut {
                    ts_ms: *ts_us as f64 / 1000.0,
                    at_index: *at_index,
                    parent_replay_id: parent_replay_id.as_deref(),
                }),
                _ => None,
            })
            .collect();
        serde_json::to_string(&forks).expect("serialization failed")
    }

    pub fn placement_count(&self) -> u32 {
        self.placements.len() as u32
    }

    pub fn input_count(&self) -> u32 {
        self.inputs.len() as u32
    }

    /// Number of recorded events in the current session's own event log.
    /// For a fresh live session this grows with each recorded input/output; for a
    /// pure replay session it stays at 0 until a fork happens.
    pub fn event_count(&self) -> u32 {
        self.inner.event_count() as u32
    }

    /// Index into the replay event log of the next event to be processed.
    /// Suitable as an argument to `fork_at` when the caller wants to fork at the
    /// current playback position.
    pub fn replay_cursor(&self) -> u32 {
        self.inner.replay_cursor() as u32
    }

    /// JSON array of every unique scoring sequence reachable from the current board
    /// within `max_depth` piece placements. Each entry is
    /// `{ events: WasmScoringEvent[], pieces_used: number }`. The empty sequence is
    /// always included (with `pieces_used = 0`) as a baseline.
    ///
    /// Guidance: `max_depth = 3` is snappy; 4 is seconds-slow; 5+ is offline-only.
    pub fn score_tree_json(&self, max_depth: u32, allow_hold: bool) -> String {
        let board = self.inner.local_core().board().clone();
        let active = self.inner.local_core().active_piece().map(|s| s.piece);
        let held = self.inner.local_core().held_piece();
        let queue: Vec<Piece> = self.inner.peek_queue().copied().collect();

        let result = score_tree(
            &board,
            active,
            held,
            &queue,
            ScoreTreeConfig {
                max_depth,
                allow_hold,
            },
        );

        #[derive(serde::Serialize)]
        struct WasmPlacementStep {
            piece: u8,
            hold: bool,
            orientation: u8,
            x: i32,
            y: i32,
            last_action: u8,
        }

        #[derive(serde::Serialize)]
        struct Row {
            events: Vec<WasmScoringEvent>,
            pieces_used: u32,
            score: u64,
            placements: Vec<WasmPlacementStep>,
        }

        let payload: Vec<Row> = result
            .sequences
            .into_iter()
            .map(|s| Row {
                events: s.events.iter().map(scoring_to_wasm).collect(),
                pieces_used: s.pieces_used,
                score: s.score,
                placements: s
                    .placements
                    .into_iter()
                    .map(|p| WasmPlacementStep {
                        piece: piece_to_byte(p.piece),
                        hold: p.hold,
                        orientation: p.target.state.orientation as u8,
                        x: p.target.state.x,
                        y: p.target.state.y,
                        last_action: last_action_to_byte(p.target.last_action),
                    })
                    .collect(),
            })
            .collect();

        serde_json::to_string(&payload).expect("serialization failed")
    }

    /// Shortest sequence of `MovementEvent` bytes that lands `piece_byte` at the given
    /// target position and orientation with a matching `last_action` (so spin
    /// classification is preserved). Each byte in the returned array is the same
    /// encoding accepted by [`handle_movement`]. The last byte is always
    /// `HardDrop` (9).
    ///
    /// Returns an empty array if the arguments are invalid or the target is unreachable.
    ///
    /// LastAction encoding: 0=Spawn, 1=Shift, 2=Rotate, 3=Drop, 4=Hold.
    /// Orientation encoding: 0=N, 1=E, 2=S, 3=W. Piece encoding matches `board_bytes`.
    pub fn shortest_path_bytes(
        &self,
        piece_byte: u8,
        orientation: u8,
        x: i32,
        y: i32,
        last_action_byte: u8,
    ) -> Vec<u8> {
        let Some(piece) = byte_to_piece(piece_byte) else {
            return vec![];
        };
        let Some(la) = byte_to_last_action(last_action_byte) else {
            return vec![];
        };
        let Some(orient) = byte_to_orientation(orientation) else {
            return vec![];
        };
        let target = Placement {
            state: ActivePieceState {
                piece,
                orientation: orient,
                x,
                y,
            },
            last_action: la,
        };
        match shortest_path_to(self.inner.local_core().board(), piece, target) {
            Some(events) => events.into_iter().map(movement_event_to_byte).collect(),
            None => vec![],
        }
    }

    /// JSON array of every legal placement of `piece_byte` on the current board.
    /// Piece encoding matches `board_bytes` (1=I, 2=O, 3=T, 4=S, 5=Z, 6=J, 7=L).
    /// Each entry is `{piece, orientation, x, y}`; orientation is 0=N, 1=E, 2=S, 3=W.
    pub fn legal_placements_json(&self, piece_byte: u8) -> String {
        let Some(piece) = byte_to_piece(piece_byte) else {
            return "[]".to_owned();
        };
        let placements: Vec<WasmLegalPlacement> = legal_placements(self.inner.board(), piece)
            .into_iter()
            .map(|s| WasmLegalPlacement {
                piece: piece_to_byte(s.piece),
                orientation: s.orientation as u8,
                x: s.x,
                y: s.y,
            })
            .collect();
        serde_json::to_string(&placements).expect("serialization failed")
    }
}

fn board_cell_to_byte(cell: BoardCell) -> u8 {
    match cell {
        BoardCell::Empty => 0,
        BoardCell::Piece(p) => piece_to_byte(p),
        BoardCell::Garbage => 8,
    }
}

fn piece_to_byte(piece: Piece) -> u8 {
    match piece {
        Piece::I => 1,
        Piece::O => 2,
        Piece::T => 3,
        Piece::S => 4,
        Piece::Z => 5,
        Piece::J => 6,
        Piece::L => 7,
    }
}

fn byte_to_piece(byte: u8) -> Option<Piece> {
    match byte {
        1 => Some(Piece::I),
        2 => Some(Piece::O),
        3 => Some(Piece::T),
        4 => Some(Piece::S),
        5 => Some(Piece::Z),
        6 => Some(Piece::J),
        7 => Some(Piece::L),
        _ => None,
    }
}

fn last_action_to_byte(la: LastAction) -> u8 {
    match la {
        LastAction::Spawn => 0,
        LastAction::Shift => 1,
        LastAction::Rotate => 2,
        LastAction::Drop => 3,
        LastAction::Hold => 4,
    }
}

fn byte_to_last_action(byte: u8) -> Option<LastAction> {
    match byte {
        0 => Some(LastAction::Spawn),
        1 => Some(LastAction::Shift),
        2 => Some(LastAction::Rotate),
        3 => Some(LastAction::Drop),
        4 => Some(LastAction::Hold),
        _ => None,
    }
}

fn byte_to_orientation(byte: u8) -> Option<Orientation> {
    match byte {
        0 => Some(Orientation::North),
        1 => Some(Orientation::East),
        2 => Some(Orientation::South),
        3 => Some(Orientation::West),
        _ => None,
    }
}

fn movement_event_to_byte(ev: MovementEvent) -> u8 {
    match ev {
        MovementEvent::Left => 0,
        MovementEvent::Right => 1,
        MovementEvent::DasLeft => 2,
        MovementEvent::DasRight => 3,
        MovementEvent::Clockwise => 4,
        MovementEvent::Counterclockwise => 5,
        MovementEvent::Invert => 6,
        MovementEvent::SwapHold => 7,
        MovementEvent::SoftDrop => 8,
        MovementEvent::HardDrop => 9,
    }
}
