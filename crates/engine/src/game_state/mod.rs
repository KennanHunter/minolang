mod core;
pub mod search;
mod source;
#[cfg(test)]
mod tests;

pub use self::core::GameCore;
pub use self::source::{PieceSource, RandomizerSource, ReplaySource};
pub use crate::board::ActivePieceState;
#[cfg(not(target_arch = "wasm32"))]
use crate::events::serializer::{
    FilesystemGameEventLogWriter, FilesystemGameEventLogWriterRecordError,
};
use crate::events::{ConfigEvent, InputEvent, Metadata, MovementEvent, OutputEvent, RecordedEvent};
use crate::board::Board;
use crate::piece::Piece;
use crate::randomizer::SevenBag;

use self::source::ScriptedSource;
use base64::Engine as _;
use rand::Rng;
use rand::distr::Alphanumeric;
use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::backtrace::Backtrace;

/// Per-player simulation state. The local player has one; each remote peer
/// gets one lazily when its first `GameInitInfo` arrives.
struct PlayerCore {
    core: GameCore,
    source: Box<dyn PieceSource>,
    seed: String,
}

impl PlayerCore {
    fn new_from_seed(seed: String) -> Self {
        let source = Box::new(RandomizerSource(Box::new(SevenBag::new_with_seed(&seed))));
        PlayerCore {
            core: GameCore::new(),
            source,
            seed,
        }
    }
}

pub struct GameSession {
    /// The discriminant assigned to the local player. In zen mode this is `0`.
    /// In multiplayer it's the seat handed out by the server on room join.
    pub local_discriminant: u8,

    local: PlayerCore,
    /// Cores driven by remote peers' events, keyed by discriminant. Populated
    /// on-demand when a remote `Metadata::GameInitInfo` arrives.
    remotes: HashMap<u8, PlayerCore>,

    /// Output event log. In live play this grows with every recorded action
    /// (local monotonic pushes, remote back-inserts sorted by timestamp).
    /// In replay mode this is empty until a fork happens (new inputs after
    /// branch point).
    events: Vec<(u128, u8, RecordedEvent)>,

    /// Events being replayed. `None` in live mode.
    replay_events: Option<Vec<(u128, u8, RecordedEvent)>>,
    replay_cursor: usize,

    /// Set when this session was forked from another at a specific event index.
    pub branch_event_index: Option<u32>,

    #[cfg(not(target_arch = "wasm32"))]
    log: Option<FilesystemGameEventLogWriter>,
}

impl GameSession {
    /// Create a new live game with a random seed. `local_discriminant` is the
    /// seat this player will tag their own events with (use `0` for zen).
    pub fn new_live(local_discriminant: u8) -> GameSession {
        let seed: String = rand::rng()
            .sample_iter(&Alphanumeric)
            .take(16)
            .map(char::from)
            .collect();

        let local = PlayerCore::new_from_seed(seed.clone());

        let mut session = GameSession {
            local_discriminant,
            local,
            remotes: HashMap::new(),
            events: Vec::new(),
            replay_events: None,
            replay_cursor: 0,
            branch_event_index: None,
            #[cfg(not(target_arch = "wasm32"))]
            log: None,
        };

        session.record_event(
            0,
            local_discriminant,
            RecordedEvent::Metadata(Metadata::GameInitInfo {
                game_client: "local-engine".to_owned(),
                game_version: env!("CARGO_PKG_VERSION").to_owned(),
                seed,
            }),
        );

        session
    }

    /// Create a live session seeded with a prefilled board and a scripted
    /// piece queue — the shape a lesson wants. Discriminant is `0` (lessons
    /// are single-player). Records the same `GameInitInfo` metadata as
    /// `new_live` so replay export still works.
    pub fn new_lesson(board: Board, sequence: Vec<Piece>) -> GameSession {
        let seed: String = rand::rng()
            .sample_iter(&Alphanumeric)
            .take(16)
            .map(char::from)
            .collect();

        let local = PlayerCore {
            core: GameCore::with_board(board),
            source: Box::new(ScriptedSource::new(sequence)),
            seed: seed.clone(),
        };

        let mut session = GameSession {
            local_discriminant: 0,
            local,
            remotes: HashMap::new(),
            events: Vec::new(),
            replay_events: None,
            replay_cursor: 0,
            branch_event_index: None,
            #[cfg(not(target_arch = "wasm32"))]
            log: None,
        };

        session.record_event(
            0,
            0,
            RecordedEvent::Metadata(Metadata::GameInitInfo {
                game_client: "local-engine".to_owned(),
                game_version: env!("CARGO_PKG_VERSION").to_owned(),
                seed,
            }),
        );

        session
    }

    /// Create a session that replays a recorded event log. `local_discriminant`
    /// selects which discriminant in the log drives the "local" board (typically
    /// the uploader's own seat, or `0` for zen replays).
    pub fn from_replay(
        events: Vec<(u128, u8, RecordedEvent)>,
        local_discriminant: u8,
    ) -> GameSession {
        let local_seed = events
            .iter()
            .find_map(|(_, d, e)| match e {
                RecordedEvent::Metadata(Metadata::GameInitInfo { seed, .. })
                    if *d == local_discriminant =>
                {
                    Some(seed.clone())
                }
                _ => None,
            })
            .unwrap_or_default();

        let local = PlayerCore {
            core: GameCore::new(),
            source: Box::new(ReplaySource::from_events(&events, local_discriminant)),
            seed: local_seed,
        };

        // Seed remote PlayerCores from any peer GameInitInfo in the log so
        // replays of multi-player games can also play back peer state.
        let mut remotes: HashMap<u8, PlayerCore> = HashMap::new();
        for (_, d, e) in &events {
            if *d == local_discriminant {
                continue;
            }
            if let RecordedEvent::Metadata(Metadata::GameInitInfo { seed, .. }) = e {
                remotes
                    .entry(*d)
                    .or_insert_with(|| PlayerCore::new_from_seed(seed.clone()));
            }
        }

        GameSession {
            local_discriminant,
            local,
            remotes,
            events: Vec::new(),
            replay_events: Some(events),
            replay_cursor: 0,
            branch_event_index: None,
            #[cfg(not(target_arch = "wasm32"))]
            log: None,
        }
    }

    /// Fork this session at `event_index`: re-simulate the parent's events up to that
    /// point, then switch to live input. The returned session's event log begins with a
    /// copy of the parent's first `event_index` events so the exported log stays
    /// self-contained (re-playable from scratch). New inputs are appended after that.
    /// `parent_replay_id` links back to the uploaded replay this was forked off
    /// (persisted as a `Fork` event marker in the child's log).
    /// Carries `branch_event_index` for the upload endpoint to track provenance.
    pub fn fork_at(&self, event_index: u32, parent_replay_id: Option<String>) -> GameSession {
        let source_events = self
            .replay_events
            .as_deref()
            .unwrap_or(self.events.as_slice());

        let local_disc = self.local_discriminant;

        // Count PieceSpawn events for the local discriminant before the fork
        // point to advance the local randomizer correctly.
        let pieces_before_fork = source_events
            .iter()
            .take(event_index as usize)
            .filter(|(_, d, e)| {
                *d == local_disc
                    && matches!(e, RecordedEvent::OutputEvent(OutputEvent::PieceSpawn(_)))
            })
            .count();

        let mut preserved_events: Vec<(u128, u8, RecordedEvent)> = source_events
            .iter()
            .take(event_index as usize)
            .cloned()
            .collect();

        // Record the fork itself as an event so the child's log documents where each
        // ancestor was branched from. Timestamp matches the last preserved event so the
        // marker sits on top of the fork point in the timeline.
        let fork_ts = preserved_events.last().map(|(t, _, _)| *t).unwrap_or(0);
        preserved_events.push((
            fork_ts,
            local_disc,
            RecordedEvent::Fork {
                at_index: event_index,
                parent_replay_id,
            },
        ));

        let local = PlayerCore::new_from_seed(self.local.seed.clone());

        let mut forked = GameSession {
            local_discriminant: local_disc,
            local,
            remotes: HashMap::new(),
            events: preserved_events,
            replay_events: None,
            replay_cursor: 0,
            branch_event_index: Some(event_index),
            #[cfg(not(target_arch = "wasm32"))]
            log: None,
        };

        // Advance the source past pieces already consumed by the local player before the fork.
        for _ in 0..pieces_before_fork {
            forked.local.source.next_piece();
        }

        // Re-simulate local board state up to the fork point.
        //
        // For empty-hold SwapHolds, the log stores an immediate PieceSpawn event; we
        // rely on it to spawn the new active piece rather than auto-spawning here (that
        // would double-spawn and panic once the PieceSpawn event is processed next).
        // If the caller forks BETWEEN a SwapHold and its follow-up PieceSpawn, the
        // fork returns with `active_piece = None` and the caller's spawn-if-null guard
        // (e.g. `enterHypothetical`) is expected to spawn the next piece.
        for (_, d, event) in source_events.iter().take(event_index as usize) {
            if *d != local_disc {
                continue;
            }
            match event {
                RecordedEvent::OutputEvent(OutputEvent::PieceSpawn(piece)) => {
                    forked.local.core.spawn(*piece);
                }
                RecordedEvent::Input(input) => {
                    forked.local.core.apply_input(input);
                }
                _ => {}
            }
        }

        forked
    }

    pub fn is_replay(&self) -> bool {
        self.replay_events.is_some()
    }

    /// In-place rewind of a live session: truncate `events` to `event_count`, reset
    /// core state, and re-simulate the retained local events. Unlike `fork_at`
    /// this does NOT record a new Fork marker or change `branch_event_index` —
    /// the session is conceptually the same branch, just wound back. Remote
    /// state is cleared (rewind is a single-player op in practice).
    pub fn rewind_to(&mut self, event_count: u32) {
        if self.replay_events.is_some() {
            return;
        }
        let count = (event_count as usize).min(self.events.len());
        self.events.truncate(count);

        self.local = PlayerCore::new_from_seed(self.local.seed.clone());
        self.remotes.clear();

        let local_disc = self.local_discriminant;

        // Snapshot so we can iterate without borrow conflicts.
        //
        // Same reasoning as `fork_at`: empty-hold SwapHolds are followed by a PieceSpawn
        // event in the log — that event does the spawn. Auto-spawning here would
        // double-spawn once the PieceSpawn event is processed next.
        let events = self.events.clone();
        for (_, d, event) in &events {
            if *d != local_disc {
                continue;
            }
            match event {
                RecordedEvent::OutputEvent(OutputEvent::PieceSpawn(piece)) => {
                    self.local.source.next_piece();
                    self.local.core.spawn(*piece);
                }
                RecordedEvent::Input(input) => {
                    self.local.core.apply_input(input);
                }
                _ => {}
            }
        }
    }

    pub fn event_count(&self) -> usize {
        self.events.len()
    }

    pub fn replay_cursor(&self) -> usize {
        self.replay_cursor
    }

    pub fn events(&self) -> &[(u128, u8, RecordedEvent)] {
        &self.events
    }

    /// Advance the replay by one event. Returns `true` when all events have been processed.
    pub fn advance_replay(&mut self) -> bool {
        let Some(replay_events) = &self.replay_events else {
            return true;
        };
        if self.replay_cursor >= replay_events.len() {
            return true;
        }

        let (_, disc, event) = replay_events[self.replay_cursor].clone();
        self.replay_cursor += 1;

        let target = if disc == self.local_discriminant {
            Some(&mut self.local)
        } else {
            self.remotes.get_mut(&disc)
        };

        if let Some(pc) = target {
            match event {
                RecordedEvent::OutputEvent(OutputEvent::PieceSpawn(piece)) => {
                    // Advance the source cursor so peek_pieces() stays in sync for queue display.
                    pc.source.next_piece();
                    pc.core.spawn(piece);
                }
                RecordedEvent::Input(input) => {
                    pc.core.apply_input(&input);
                    // First-hold case: active_piece is None after hold with no previous held piece.
                    // The next PieceSpawn event in the log will call core.spawn() on the next
                    // advance_replay() call — nothing to do here.
                }
                _ => {}
            }
        }

        self.replay_cursor >= self.replay_events.as_ref().map_or(0, |e| e.len())
    }

    /// Advance the replay until all events with a game-time timestamp ≤ `target_game_ms`
    /// have been processed. Returns `true` when the log is exhausted.
    pub fn advance_replay_to_ms(&mut self, target_game_ms: f64) -> bool {
        loop {
            let next_ts_ms = self
                .replay_events
                .as_ref()
                .and_then(|evs| evs.get(self.replay_cursor))
                .map(|(ts_us, _, _)| *ts_us as f64 / 1000.0);

            match next_ts_ms {
                None => return true,
                Some(ts) if ts > target_game_ms => return false,
                _ => {
                    if self.advance_replay() {
                        return true;
                    }
                }
            }
        }
    }

    /// In live mode: get the next piece from the local source, record a `PieceSpawn`
    /// event tagged with the local discriminant, and spawn it on the board.
    /// In replay mode this is a no-op (board state is driven by `advance_replay`).
    pub fn spawn_next_piece(&mut self, t: u128) {
        if self.is_replay() {
            return;
        }
        let piece = self.local.source.next_piece();
        self.record_event(
            t,
            self.local_discriminant,
            RecordedEvent::OutputEvent(OutputEvent::PieceSpawn(piece)),
        );
        self.local.core.spawn(piece);
    }

    /// In live mode: record a handling config event. Replay mode ignores.
    pub fn record_handling(&mut self, t: u128, das: u16, arr: u16, dcd: u16, sdf: u16) {
        if self.is_replay() {
            return;
        }
        self.record_event(
            t,
            self.local_discriminant,
            RecordedEvent::Config(ConfigEvent::Handling { das, arr, dcd, sdf }),
        );
    }

    /// Return the most recent handling config recorded for the local player
    /// (either in live mode's own event log or in the replay events being
    /// played back).
    pub fn recorded_handling(&self) -> Option<(u16, u16, u16, u16)> {
        let source = self
            .replay_events
            .as_deref()
            .unwrap_or(self.events.as_slice());
        let local_disc = self.local_discriminant;
        source.iter().rev().find_map(|(_, d, e)| match e {
            RecordedEvent::Config(ConfigEvent::Handling { das, arr, dcd, sdf })
                if *d == local_disc =>
            {
                Some((*das, *arr, *dcd, *sdf))
            }
            _ => None,
        })
    }

    /// In live mode: record the input tagged with the local discriminant and
    /// apply it to the board. In replay mode this is a no-op (board state is
    /// driven by `advance_replay`).
    pub fn handle_input(&mut self, t: u128, event: InputEvent) {
        if self.is_replay() {
            return;
        }
        self.record_event(
            t,
            self.local_discriminant,
            RecordedEvent::Input(event.clone()),
        );
        self.local.core.apply_input(&event);

        // First-hold case: if SwapHold left active_piece as None (no held piece before),
        // immediately get the next piece from the source.
        if matches!(event, InputEvent::Movement(MovementEvent::SwapHold))
            && self.local.core.active_piece().is_none()
        {
            self.spawn_next_piece(t);
        }
    }

    /// Accept a remotely-produced event: insert into the event log at the
    /// position keeping timestamps sorted, and apply it to the matching remote
    /// core. A remote peer's first event should be `Metadata::GameInitInfo`
    /// so we know its seed; events for an unknown discriminant that arrive
    /// before its init are silently dropped.
    pub fn record_remote_event(&mut self, t: u128, discriminant: u8, event: RecordedEvent) {
        debug_assert!(
            discriminant != self.local_discriminant,
            "record_remote_event called with local discriminant"
        );

        // Seed a new PlayerCore if this discriminant is introducing itself.
        if let RecordedEvent::Metadata(Metadata::GameInitInfo { seed, .. }) = &event {
            self.remotes
                .entry(discriminant)
                .or_insert_with(|| PlayerCore::new_from_seed(seed.clone()));
        }

        // Apply to the matching remote core if we know about it.
        if let Some(pc) = self.remotes.get_mut(&discriminant) {
            match &event {
                RecordedEvent::OutputEvent(OutputEvent::PieceSpawn(piece)) => {
                    pc.source.next_piece();
                    pc.core.spawn(*piece);
                }
                RecordedEvent::Input(input) => {
                    pc.core.apply_input(input);
                }
                _ => {}
            }
        }

        // Back-insert into the event log at the sorted position (partition
        // point over the timestamp — all events with ts <= t sort before).
        let insert_at = self.events.partition_point(|(ts, _, _)| *ts <= t);

        #[cfg(not(target_arch = "wasm32"))]
        if let Some(l) = &mut self.log {
            let _ = l.record(t, discriminant, &event);
        }

        self.events.insert(insert_at, (t, discriminant, event));
    }

    // Convenience delegates to the local `GameCore` — callers don't need to reach
    // through `.local.core`.

    pub fn active_piece(&self) -> Option<&ActivePieceState> {
        self.local.core.active_piece()
    }

    pub fn held_piece(&self) -> Option<Piece> {
        self.local.core.held_piece()
    }

    pub fn board(&self) -> &crate::board::Board {
        self.local.core.board()
    }

    pub fn is_piece_grounded(&self) -> bool {
        self.local.core.is_piece_grounded()
    }

    pub fn peek_queue(&self) -> Box<dyn Iterator<Item = &Piece> + '_> {
        self.local.source.peek_pieces()
    }

    pub fn is_next_piece_spawnable(&self) -> bool {
        match self.local.source.peek_pieces().next() {
            None => true,
            Some(&piece) => self.local.core.is_piece_spawnable(piece),
        }
    }

    pub fn last_lock_cleared(&self) -> u32 {
        self.local.core.last_lock_cleared
    }

    pub fn total_lines_cleared(&self) -> u32 {
        self.local.core.total_lines_cleared
    }

    pub fn last_scoring_event(&self) -> Option<&crate::scoring::ScoringEvent> {
        self.local.core.last_scoring()
    }

    pub fn combo(&self) -> u32 {
        self.local.core.combo()
    }

    pub fn back_to_back(&self) -> u32 {
        self.local.core.back_to_back()
    }

    /// Read-only access to the local `GameCore`. Public for the wasm layer
    /// which wants to reach into board and active piece state directly.
    pub fn local_core(&self) -> &GameCore {
        &self.local.core
    }

    /// Read-only access to a remote peer's `GameCore` (if one has been
    /// constructed — a peer core is created lazily when its `GameInitInfo`
    /// arrives via `record_remote_event`).
    pub fn remote_core(&self, discriminant: u8) -> Option<&GameCore> {
        self.remotes.get(&discriminant).map(|p| &p.core)
    }

    pub fn export_event_log(&self) -> String {
        let bytes = bincode::serialize(&self.events).expect("event log serialization failed");
        base64::engine::general_purpose::STANDARD.encode(&bytes)
    }

    pub fn replay_duration_ms(&self) -> f64 {
        self.replay_events
            .as_ref()
            .and_then(|evs| evs.last())
            .map(|(ts_us, _, _)| *ts_us as f64 / 1000.0)
            .unwrap_or(0.0)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn start_log(&mut self, mut log: FilesystemGameEventLogWriter) -> Result<(), LogBindError> {
        if self.log.is_some() {
            return Err(LogBindError::AlreadyBound {
                backtrace: Backtrace::capture(),
            });
        }
        for (t, disc, event) in &self.events {
            log.record(*t, *disc, event)?;
        }
        self.log = Some(log);
        Ok(())
    }

    fn record_event(&mut self, t: u128, discriminant: u8, event: RecordedEvent) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(l) = &mut self.log {
            let _ = l.record(t, discriminant, &event);
        }

        self.events.push((t, discriminant, event));
    }
}

// ---------------------------------------------------------------------------
// Error types
// ---------------------------------------------------------------------------

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, thiserror::Error)]
pub enum LogBindError {
    #[error("Log was already bound")]
    AlreadyBound { backtrace: Backtrace },

    #[error("Failed to catch up to event history: {err}")]
    FilesystemGameEventLogWriterRecord {
        #[from]
        err: FilesystemGameEventLogWriterRecordError,
        backtrace: Backtrace,
    },
}
