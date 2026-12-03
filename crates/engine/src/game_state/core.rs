use crate::board::{ActivePieceState, Board, ReadBoard, can_place};
use crate::events::{GameEvent, InputEvent, MovementEvent};
use crate::piece::Piece;
use crate::rotation::Orientation;
use crate::scoring::{
    LastAction, LineClearKind, ScoringEvent, ScoringState, classify_spin, next_b2b, next_combo,
};

pub struct GameCore {
    pub(super) board: Board,
    pub(super) active_piece: Option<ActivePieceState>,
    pub(super) held_piece: Option<Piece>,
    pub(super) can_hold: bool,
    pub total_lines_cleared: u32,
    pub last_lock_cleared: u32,
    pub(super) last_action: LastAction,
    pub(super) scoring: ScoringState,
    pub(super) last_scoring: Option<ScoringEvent>,
}

impl Default for GameCore {
    fn default() -> Self {
        Self::new()
    }
}

impl GameCore {
    pub fn new() -> Self {
        Self::with_board(Board::new(10, 24))
    }

    /// Build a `GameCore` seeded with a pre-existing board (e.g. for lessons
    /// that start from a prefilled pattern). Everything else defaults as in `new()`.
    pub fn with_board(board: Board) -> Self {
        GameCore {
            board,
            active_piece: None,
            held_piece: None,
            can_hold: true,
            total_lines_cleared: 0,
            last_lock_cleared: 0,
            last_action: LastAction::Spawn,
            scoring: ScoringState::default(),
            last_scoring: None,
        }
    }

    /// Spawn a specific piece as the active piece.
    ///
    /// Callers must ensure the previous piece was locked first. We only
    /// `debug_assert` this — panicking here in wasm release builds would
    /// leave wasm-bindgen's WasmRefCell borrowed (panic=abort skips unwind),
    /// wedging every subsequent method call on the `GameState` with a
    /// "recursive use of an object" error.
    pub fn spawn(&mut self, piece: Piece) {
        debug_assert!(
            self.active_piece.is_none(),
            "active piece must be locked before spawning"
        );
        self.active_piece = Some(ActivePieceState {
            piece,
            orientation: Orientation::North,
            x: (self.board.width() as i32 / 2) - 1,
            y: self.board.height() as i32 - 4,
        });
        self.can_hold = true;
        self.last_action = LastAction::Spawn;
    }

    pub fn last_scoring(&self) -> Option<&ScoringEvent> {
        self.last_scoring.as_ref()
    }

    pub fn combo(&self) -> u32 {
        self.scoring.combo
    }

    pub fn back_to_back(&self) -> u32 {
        self.scoring.back_to_back
    }

    /// Apply an input event to the board.
    /// Returns `Some(lines_cleared)` when a piece locks (hard drop or gravity place), `None` otherwise.
    pub fn apply_input(&mut self, event: &InputEvent) -> Option<u32> {
        match event {
            InputEvent::Movement(mv) => self.handle_movement(mv),
            InputEvent::GameEvent(ge) => self.handle_game_event(ge),
        }
    }

    pub fn active_piece(&self) -> Option<&ActivePieceState> {
        self.active_piece.as_ref()
    }

    pub fn held_piece(&self) -> Option<Piece> {
        self.held_piece
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    pub fn is_piece_grounded(&self) -> bool {
        match &self.active_piece {
            None => false,
            Some(s) => s.is_grounded(&self.board),
        }
    }

    /// Returns the y coordinate where the active piece would land if hard-dropped now.
    pub fn ghost_y(&self) -> Option<i32> {
        let state = self.active_piece.as_ref()?;
        Some(state.hard_drop(&self.board).y)
    }

    /// Check whether `piece` can spawn at the default spawn position.
    pub fn is_piece_spawnable(&self, piece: Piece) -> bool {
        let spawn = ActivePieceState {
            piece,
            orientation: Orientation::North,
            x: self.board.width() as i32 / 2 - 1,
            y: self.board.height() as i32 - 4,
        };
        can_place(&self.board, spawn.cells(), spawn.x, spawn.y)
    }

    fn handle_movement(&mut self, event: &MovementEvent) -> Option<u32> {
        match event {
            MovementEvent::Left | MovementEvent::DasLeft => {
                self.try_shift(-1);
                None
            }
            MovementEvent::Right | MovementEvent::DasRight => {
                self.try_shift(1);
                None
            }
            MovementEvent::Clockwise => {
                self.try_rotate(|o| o.clockwise());
                None
            }
            MovementEvent::Counterclockwise => {
                self.try_rotate(|o| o.counter_clockwise());
                None
            }
            MovementEvent::Invert => {
                self.try_rotate(|o| o.flip());
                None
            }
            MovementEvent::SoftDrop => {
                self.try_soft_drop();
                None
            }
            MovementEvent::HardDrop => Some(self.do_hard_drop()),
            MovementEvent::SwapHold => {
                self.try_hold();
                None
            }
        }
    }

    fn handle_game_event(&mut self, event: &GameEvent) -> Option<u32> {
        match event {
            GameEvent::GravityDown => {
                self.try_soft_drop();
                None
            }
            GameEvent::GravityPlace => Some(self.do_hard_drop()),
        }
    }

    fn try_shift(&mut self, dx: i32) {
        if let Some(state) = &self.active_piece
            && let Some(next) = state.try_shift(&self.board, dx)
        {
            self.active_piece = Some(next);
            self.last_action = LastAction::Shift;
        }
    }

    fn try_rotate<F: Fn(Orientation) -> Orientation>(&mut self, f: F) {
        if let Some(state) = &self.active_piece
            && let Some(next) = state.try_rotate(&self.board, f(state.orientation))
        {
            self.active_piece = Some(next);
            self.last_action = LastAction::Rotate;
        }
    }

    fn try_soft_drop(&mut self) {
        if let Some(state) = &self.active_piece
            && let Some(next) = state.try_soft_drop(&self.board)
        {
            self.active_piece = Some(next);
            self.last_action = LastAction::Drop;
        }
    }

    pub(super) fn do_hard_drop(&mut self) -> u32 {
        let Some(state) = self.active_piece.take() else {
            return 0;
        };
        let landed = state.hard_drop(&self.board);
        let spin = classify_spin(&self.board, &landed, self.last_action);
        let cleared = self
            .board
            .lock(landed.cells(), landed.x, landed.y, landed.piece);
        let lines = LineClearKind::from_count(cleared);
        let perfect_clear = cleared > 0 && self.board.is_empty();
        let combo = next_combo(self.scoring.combo, lines);
        let back_to_back = next_b2b(self.scoring.back_to_back, spin, lines);
        self.scoring = ScoringState {
            combo,
            back_to_back,
        };
        self.last_scoring = Some(ScoringEvent {
            piece: landed.piece,
            spin,
            lines,
            perfect_clear,
            combo,
            back_to_back,
        });
        self.last_lock_cleared = cleared;
        self.total_lines_cleared += cleared;
        cleared
    }

    /// Swap the active piece with the held piece.
    /// If there was no held piece, `active_piece` is set to `None` — the caller must spawn the
    /// next piece (via `spawn`) after observing the empty active slot.
    pub(super) fn try_hold(&mut self) {
        if !self.can_hold {
            return;
        }
        let Some(state) = self.active_piece.take() else {
            return;
        };
        let current_piece = state.piece;
        let previously_held = self.held_piece.replace(current_piece);
        if let Some(swap) = previously_held {
            self.active_piece = Some(ActivePieceState {
                piece: swap,
                orientation: Orientation::North,
                x: (self.board.width() as i32 / 2) - 1,
                y: self.board.height() as i32 - 4,
            });
        }
        // If previously_held was None: active_piece is now None.
        // The session layer calls spawn_next_piece() when it detects this.
        self.can_hold = false;
        self.last_action = LastAction::Hold;
    }
}
