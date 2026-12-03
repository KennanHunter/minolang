use super::heuristic::score_sequence;
use super::placements::{Placement, legal_placements_with_action};
use crate::board::Board;
use crate::piece::Piece;
use crate::scoring::{LineClearKind, ScoringEvent, classify_spin, next_b2b, next_combo};
use std::collections::{HashMap, HashSet, VecDeque};

/// Configuration for [`score_tree`].
///
/// The BFS branching factor is roughly 30–40 placements per piece; with `allow_hold`
/// enabled it roughly doubles. Practical guidance:
/// - `max_depth = 3` — ~half a million nodes, snappy in native.
/// - `max_depth = 4` — tens of millions, seconds in native, likely too slow for wasm.
/// - `max_depth = 5+` — offline analysis only.
#[derive(Debug, Clone, Copy)]
pub struct ScoreTreeConfig {
    /// Maximum number of pieces placed on any explored path. Search also stops when the
    /// available piece stream is exhausted.
    pub max_depth: u32,
    /// If true, "swap the hold slot, then place" is explored as an additional branch at
    /// every step where holding is legal.
    pub allow_hold: bool,
}

/// One step of a sequence's execution plan: which piece was placed, whether the hold
/// slot was swapped just before placing it, and where it landed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlacementStep {
    /// The piece that was actually placed. When `hold` is true this is either the
    /// previously-held piece (case 1) or the piece pulled after swapping the current
    /// active into an empty hold slot (case 2).
    pub piece: Piece,
    /// True if the hold slot was swapped immediately before this placement.
    pub hold: bool,
    /// The target placement (position, orientation, and pre-hard-drop last action).
    pub target: Placement,
}

/// One unique scoring sequence reachable within the caller's piece budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreTreeSequence {
    /// Non-zero-line scoring events on the shortest path that first realized this
    /// sequence, in placement order.
    pub events: Vec<ScoringEvent>,
    /// Number of pieces placed to realize `events`. `>= events.len()` because zero-line
    /// locks pad the path without extending the sequence.
    pub pieces_used: u32,
    /// Heuristic score of the sequence (see [`super::score_sequence`]). Higher is better.
    /// The result vector in [`ScoreTreeResult`] is sorted by this field descending.
    pub score: u64,
    /// The full placement chain that first realized this sequence. `placements.len()`
    /// equals `pieces_used`. Callers can walk this list to replay the sequence step by
    /// step (fire `SwapHold` if the step's `hold` is true, then movement events from
    /// `shortest_path_to(current_board, step.piece, step.target)`).
    pub placements: Vec<PlacementStep>,
}

/// Result of a [`score_tree`] search.
#[derive(Debug, Clone)]
pub struct ScoreTreeResult {
    /// Every unique scoring sequence discovered, ordered by heuristic score descending.
    /// The empty sequence `[]` is always included (with `pieces_used = 0`) as a baseline.
    pub sequences: Vec<ScoreTreeSequence>,
    /// Nodes popped from the BFS queue.
    pub visited: u64,
    /// Child nodes skipped due to the visited-set dedupe.
    pub pruned: u64,
}

#[derive(Hash, PartialEq, Eq)]
struct VisitedKey {
    board_hash: u64,
    held: Option<Piece>,
    queue_idx: usize,
    events: Box<[ScoringEvent]>,
}

struct Node {
    board: Board,
    held: Option<Piece>,
    queue_idx: usize,
    combo: u32,
    b2b: u32,
    events: Vec<ScoringEvent>,
    placements: Vec<PlacementStep>,
    depth: u32,
}

/// BFS every ordered sequence of non-zero scoring events reachable from the given state
/// within `config.max_depth` piece placements. BFS ordering guarantees each sequence is
/// recorded at the minimum piece count needed to produce it.
///
/// `active_piece` and `queue` are flattened into a single stream: the active piece is
/// placed first if present, then the queue in order. When `allow_hold` is true, each
/// step also branches on swapping the hold slot before placing.
pub fn score_tree(
    board: &Board,
    active_piece: Option<Piece>,
    held_piece: Option<Piece>,
    queue: &[Piece],
    config: ScoreTreeConfig,
) -> ScoreTreeResult {
    let mut stream: Vec<Piece> = Vec::with_capacity(queue.len() + 1);
    stream.extend(active_piece);
    stream.extend(queue.iter().copied());

    // For each unique event sequence: (pieces_used, placement chain that realized it).
    let mut sequences: HashMap<Box<[ScoringEvent]>, (u32, Vec<PlacementStep>)> = HashMap::new();
    sequences.insert(Box::new([]), (0, Vec::new()));

    let mut visited_set: HashSet<VisitedKey> = HashSet::new();
    let mut bfs: VecDeque<Node> = VecDeque::new();
    let mut visited = 0u64;
    let mut pruned = 0u64;

    bfs.push_back(Node {
        board: board.clone(),
        held: held_piece,
        queue_idx: 0,
        combo: 0,
        b2b: 0,
        events: Vec::new(),
        placements: Vec::new(),
        depth: 0,
    });

    while let Some(node) = bfs.pop_front() {
        visited += 1;
        if node.depth >= config.max_depth {
            continue;
        }

        // Enumerate placement branches: (piece_to_place, hold_used, new_held, next_queue_idx).
        let mut branches: Vec<(Piece, bool, Option<Piece>, usize)> = Vec::new();
        if let Some(&current) = stream.get(node.queue_idx) {
            branches.push((current, false, node.held, node.queue_idx + 1));
        }
        if config.allow_hold {
            match node.held {
                Some(h) => {
                    if let Some(&current) = stream.get(node.queue_idx) {
                        branches.push((h, true, Some(current), node.queue_idx + 1));
                    }
                }
                None => {
                    if let (Some(&current), Some(&after)) =
                        (stream.get(node.queue_idx), stream.get(node.queue_idx + 1))
                    {
                        branches.push((after, true, Some(current), node.queue_idx + 2));
                    }
                }
            }
        }

        for (piece, hold, new_held, new_queue_idx) in branches {
            for placement in legal_placements_with_action(&node.board, piece) {
                let mut new_board = node.board.clone();
                let spin = classify_spin(&new_board, &placement.state, placement.last_action);
                let cleared = new_board.lock(
                    placement.state.cells(),
                    placement.state.x,
                    placement.state.y,
                    piece,
                );
                let lines = LineClearKind::from_count(cleared);
                let is_pc = cleared > 0 && board_is_empty(&new_board);
                let combo = next_combo(node.combo, lines);
                let b2b = next_b2b(node.b2b, spin, lines);

                let mut new_events = node.events.clone();
                let mut new_placements = node.placements.clone();
                new_placements.push(PlacementStep {
                    piece,
                    hold,
                    target: placement,
                });

                if lines != LineClearKind::Zero {
                    new_events.push(ScoringEvent {
                        piece,
                        spin,
                        lines,
                        perfect_clear: is_pc,
                        combo,
                        back_to_back: b2b,
                    });
                    let key: Box<[ScoringEvent]> = new_events.clone().into_boxed_slice();
                    sequences
                        .entry(key)
                        .or_insert_with(|| (node.depth + 1, new_placements.clone()));
                }

                let visited_key = VisitedKey {
                    board_hash: rapidhash_board(&new_board),
                    held: new_held,
                    queue_idx: new_queue_idx,
                    events: new_events.clone().into_boxed_slice(),
                };
                if !visited_set.insert(visited_key) {
                    pruned += 1;
                    continue;
                }

                bfs.push_back(Node {
                    board: new_board,
                    held: new_held,
                    queue_idx: new_queue_idx,
                    combo,
                    b2b,
                    events: new_events,
                    placements: new_placements,
                    depth: node.depth + 1,
                });
            }
        }
    }

    let mut out: Vec<ScoreTreeSequence> = sequences
        .into_iter()
        .map(|(events, (pieces_used, placements))| {
            let events = events.into_vec();
            let score = score_sequence(&events);
            ScoreTreeSequence {
                events,
                pieces_used,
                score,
                placements,
            }
        })
        .collect();
    // Sort so the best route is first: highest heuristic score, then fewest pieces,
    // then a stable tie-break on the event debug format so the ordering is
    // deterministic across HashMap iteration randomness.
    out.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.pieces_used.cmp(&b.pieces_used))
            .then_with(|| a.events.len().cmp(&b.events.len()))
            .then_with(|| format!("{:?}", a.events).cmp(&format!("{:?}", b.events)))
    });

    ScoreTreeResult {
        sequences: out,
        visited,
        pruned,
    }
}

fn rapidhash_board(board: &Board) -> u64 {
    board.rapidhash()
}

fn board_is_empty(board: &Board) -> bool {
    use crate::board::ReadBoard;
    board.is_empty()
}
