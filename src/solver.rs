//! 2D scrabble solver, implementing the move generator of Appel &
//! Jacobson, "The world's fastest Scrabble program" (CACM 31(5), 1988).
//!
//! 1. **cross-checks**: for every empty square, the set of letters that
//!    form a legal word in the perpendicular direction (any letter when
//!    the square has no perpendicular neighbour) — stored as bitmasks;
//! 2. **anchors**: the empty squares adjacent to a tile; every legal move
//!    covers at least one of them (the first move of the game covers the
//!    center square instead);
//! 3. **left parts**: for each anchor, the tiles immediately to its left
//!    — the contiguous run already on the board, or every rack prefix
//!    fitting on the non-anchor squares left of it (at most `limit`);
//! 4. **extend right**: from each left part, a pruned walk of the
//!    dictionary trie through the anchor — board tiles are consumed, rack
//!    tiles are placed within their cross-check set — recording every
//!    whole word. Each move is generated exactly once, at its anchor;
//! 5. plays are scored (main word + cross words, with the premium squares
//!    of the standard 15x15 board) and sorted by score.
//!
//! Jokers behave as the blanks of the paper: any letter may be drawn from
//! them, scoring 0. Board wildcard tiles (`'*'`) match any letter and
//! score 0. A premium square only counts for a newly placed tile: never
//! for a tile already on the board.

use std::collections::HashSet;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::dictionary::{load_and_validate_dictionary, rack_counts, TrieNode, WordIndex};
use crate::get_letter_value;
use crate::grid2d::{adjacent_positions, Grid2D, EMPTY, WILDCARD};
use crate::premium::{premium_at, Premium};
use crate::ScoredWord;

/// A possible play: a dictionary word placed on the board, with its score.
#[pyclass]
#[derive(Debug, Clone)]
pub struct Play {
    /// The dictionary word that is placed.
    #[pyo3(get)]
    pub word: String,
    /// Scrabble score of the play: main word + cross words, jokers score 0,
    /// premium squares of the standard 15x15 board included (they only count
    /// for newly placed tiles).
    #[pyo3(get)]
    pub score: u32,
    /// Row of the first cell of the word.
    #[pyo3(get)]
    pub row: usize,
    /// Column of the first cell of the word.
    #[pyo3(get)]
    pub col: usize,
    /// True when the word is placed horizontally, false when vertically.
    #[pyo3(get)]
    pub horizontal: bool,
    /// Indices within `word` that were played with a joker.
    #[pyo3(get)]
    pub joker_positions: Vec<usize>,
    /// Newly placed tiles as `(row, col, letter)`.
    #[pyo3(get)]
    pub placed: Vec<(usize, usize, char)>,
}

#[pymethods]
impl Play {
    #[new]
    #[allow(clippy::too_many_arguments)]
    fn new(
        word: String,
        score: u32,
        row: usize,
        col: usize,
        horizontal: bool,
        joker_positions: Vec<usize>,
        placed: Vec<(usize, usize, char)>,
    ) -> Self {
        Self {
            word,
            score,
            row,
            col,
            horizontal,
            joker_positions,
            placed,
        }
    }

    fn __repr__(&self) -> String {
        let dir = if self.horizontal { "H" } else { "V" };
        format!(
            "Play(word='{}', score={}, at=({},{}) {}, jokers={:?})",
            self.word, self.score, self.row, self.col, dir, self.joker_positions
        )
    }
}

/// The two text grids of the one-letter investigation of `2D_SOLVER.md`:
/// `horizontal` holds the letters placeable along the rows (constraining
/// vertical words), `vertical` the letters placeable along the columns
/// (constraining horizontal words).
pub struct AnchorGrids {
    pub horizontal: Vec<Vec<String>>,
    pub vertical: Vec<Vec<String>>,
}

/// Parse and validate a rack: letters only (uppercased, sorted). Duplicates
/// are kept: two identical letters can be used in the same word. Jokers are a
/// separate parameter, so `'*'` in the rack is rejected.
fn parse_rack(rack: &str) -> Result<Vec<char>, String> {
    let mut letters = Vec::new();
    for c in rack.chars() {
        let u = c.to_ascii_uppercase();
        if u == WILDCARD {
            return Err(
                "rack must contain only letters A-Z; pass jokers via the jokers parameter"
                    .to_string(),
            );
        }
        if !u.is_ascii_uppercase() {
            return Err(format!("invalid rack letter {c:?}"));
        }
        letters.push(u);
    }
    letters.sort_unstable();
    Ok(letters)
}

/// Validate a radical (a board window): letters `A`-`Z` at their index,
/// `'+'` free slots and `'*'` wildcard tiles, uppercased.
fn parse_radical(radical: &str) -> Result<Vec<char>, String> {
    radical
        .chars()
        .map(|c| {
            let u = c.to_ascii_uppercase();
            match u {
                'A'..='Z' | EMPTY | WILDCARD => Ok(u),
                _ => Err(format!("invalid radical cell {c:?}")),
            }
        })
        .collect()
}

/// Candidate letters for the one-letter investigation: the (deduplicated)
/// rack letters, or every letter when the player holds at least one joker.
fn candidate_letters(rack: &[char], jokers: usize) -> Vec<char> {
    if jokers > 0 {
        return (0..26).map(|i| (b'A' + i) as char).collect();
    }
    let mut candidates = rack.to_vec();
    candidates.dedup();
    candidates
}

/// The contiguous segment of `line` through position `p` with `c` placed at `p`.
fn segment_at(line: &[char], p: usize, c: char) -> Vec<char> {
    let mut seg = Vec::new();
    let mut i = p;
    while i > 0 && line[i - 1] != EMPTY {
        i -= 1;
    }
    seg.extend_from_slice(&line[i..p]);
    seg.push(c);
    let mut j = p + 1;
    while j < line.len() && line[j] != EMPTY {
        seg.push(line[j]);
        j += 1;
    }
    seg
}

/// Bitmask with all 26 letters set: the cross-check set of an empty square
/// with no perpendicular neighbour, where any letter is placeable.
const ANY_LETTER: u32 = 0x3FF_FFFF;

/// The cross-check sets, one bitmask per square and per word direction:
/// `for_horizontal[r * n + c]` holds the letters a tile placed at `(r, c)`
/// may take within a *horizontal* word — the letters forming a dictionary
/// word in the column through the square; `for_vertical` is the symmetric
/// row check for vertical words.
pub struct CrossChecks {
    pub for_horizontal: Vec<u32>,
    pub for_vertical: Vec<u32>,
}

/// The cross-checks of every empty square of the board (paper §3.1.1),
/// intersected with the candidate letters (the rack, or all letters with
/// a joker): a letter that cannot be placed is not worth a bit.
pub fn compute_cross_checks(
    grid: &Grid2D,
    rack: &[char],
    jokers: usize,
    index: &WordIndex,
) -> CrossChecks {
    let n = grid.size;
    let candidates = candidate_letters(rack, jokers);
    let mut out = CrossChecks {
        for_horizontal: vec![ANY_LETTER; n * n],
        for_vertical: vec![ANY_LETTER; n * n],
    };
    for r in 0..n {
        for c in 0..n {
            if !grid.is_empty(r, c) {
                continue;
            }
            if adjacent_along(grid, r, c, true) {
                let col = grid.col(c);
                out.for_horizontal[r * n + c] = candidate_mask(&candidates, |&ch| {
                    index.matches_pattern(&segment_at(&col, r, ch))
                });
            }
            if adjacent_along(grid, r, c, false) {
                let row = grid.row(r);
                out.for_vertical[r * n + c] = candidate_mask(&candidates, |&ch| {
                    index.matches_pattern(&segment_at(&row, c, ch))
                });
            }
        }
    }
    out
}

/// Bitmask of the candidate letters passing `valid`.
fn candidate_mask(candidates: &[char], valid: impl Fn(&char) -> bool) -> u32 {
    candidates
        .iter()
        .filter(|&ch| valid(ch))
        .fold(0u32, |mask, &ch| mask | (1 << (ch as u8 - b'A')))
}

/// The letters of a cross-check bitmask, sorted, as a string.
fn mask_letters(mask: u32) -> String {
    (0..26)
        .filter(|&li| mask & (1 << li) != 0)
        .map(|li| (b'A' + li as u8) as char)
        .collect()
}

impl CrossChecks {
    /// The one-letter investigation as the two text grids of
    /// `2D_SOLVER.md`: for each empty cell adjacent along the checked
    /// line, the placeable letters, `""` elsewhere. On an empty board the
    /// two grids only mark the center cell, where the first word passes.
    pub fn anchor_grids(&self, grid: &Grid2D, rack: &[char], jokers: usize) -> AnchorGrids {
        let n = grid.size;
        if !grid.has_letters() {
            let letters = mask_letters(candidate_mask(&candidate_letters(rack, jokers), |_| true));
            let mut rows = vec![vec![String::new(); n]; n];
            let (cr, cc) = grid.center();
            rows[cr][cc] = letters;
            return AnchorGrids {
                horizontal: rows.clone(),
                vertical: rows,
            };
        }
        AnchorGrids {
            horizontal: self.strings(grid, false),
            vertical: self.strings(grid, true),
        }
    }

    /// One text grid: the placeable letters of the empty cells adjacent
    /// along their row (`column_check == false`) or their column.
    fn strings(&self, grid: &Grid2D, column_check: bool) -> Vec<Vec<String>> {
        let n = grid.size;
        (0..n)
            .map(|r| {
                (0..n)
                    .map(|c| {
                        if !grid.is_empty(r, c) || !adjacent_along(grid, r, c, column_check) {
                            return String::new();
                        }
                        let mask = if column_check {
                            self.for_horizontal[r * n + c]
                        } else {
                            self.for_vertical[r * n + c]
                        };
                        mask_letters(mask)
                    })
                    .collect()
            })
            .collect()
    }
}

/// Is the empty cell `(r, c)` adjacent to a tile along its column
/// (`column_check == true`) or along its row?
fn adjacent_along(grid: &Grid2D, r: usize, c: usize, column_check: bool) -> bool {
    let n = grid.size;
    if column_check {
        (r > 0 && grid.is_letter(r - 1, c)) || (r + 1 < n && grid.is_letter(r + 1, c))
    } else {
        (c > 0 && grid.is_letter(r, c - 1)) || (c + 1 < n && grid.is_letter(r, c + 1))
    }
}

/// Render one anchor grid in the style of `2D_SOLVER.md`: tiles as letters,
/// placeable cells as their letters (or `(L|T)`), `!` for cells adjacent in
/// the grid's direction where nothing is placeable, `+` elsewhere.
fn render_anchor_grid(grid: &Grid2D, letters: &[Vec<String>], column_check: bool) -> String {
    let n = grid.size;
    let mut out = String::new();
    for r in 0..n {
        let mut cells = Vec::new();
        for c in 0..n {
            let cell = grid.get(r, c);
            let display = if cell != EMPTY {
                cell.to_string()
            } else if adjacent_along(grid, r, c, column_check) && !letters[r][c].is_empty() {
                format!(
                    "({})",
                    letters[r][c]
                        .chars()
                        .map(|c| c.to_string())
                        .collect::<Vec<_>>()
                        .join("|")
                )
            } else if adjacent_along(grid, r, c, column_check) {
                "!".to_string()
            } else {
                EMPTY.to_string()
            };
            cells.push(display);
        }
        out.push_str(&cells.join(" "));
        if r + 1 < n {
            out.push('\n');
        }
    }
    out
}

/// Render the two anchor grids of the one-letter investigation, with the
/// headers used in `2D_SOLVER.md`.
pub fn render_anchor_grids(grid: &Grid2D, anchors: &AnchorGrids) -> String {
    format!(
        "horizontal anchors (to form vertical words)\n{}\n\nvertical anchors (to form horizontal words)\n{}",
        render_anchor_grid(grid, &anchors.horizontal, false),
        render_anchor_grid(grid, &anchors.vertical, true),
    )
}

/// One line of the board — a row for across words, a column for down
/// words — searched around one anchor at a time, as in the paper: left
/// parts are placed first, then extended rightwards through the anchor.
struct LineSearch<'a> {
    grid: &'a Grid2D,
    index: &'a WordIndex,
    /// The line being searched.
    line: &'a [char],
    /// Row number for across words, column number for down words.
    line_idx: usize,
    /// True when the line is a row.
    horizontal: bool,
    /// Cross-check bitmasks of the word direction, indexed like the grid.
    cross: &'a [u32],
    /// Rack letter counts and remaining jokers.
    rack: [usize; 26],
    jokers: usize,
    /// Search state: the word built so far, which of its letters were
    /// played as jokers, the tiles it placed (line position, letter) and
    /// the line position of its first letter.
    word: Vec<char>,
    joker_flags: Vec<bool>,
    placed: Vec<(usize, char)>,
    start: usize,
    /// The plays found by the search.
    plays: Vec<Play>,
}

impl<'a> LineSearch<'a> {
    /// Generate every move anchored at `anchor` (paper §3.3). When the
    /// square left of the anchor is occupied, the left part is the
    /// contiguous run of tiles already on the board (§3.4.1); otherwise
    /// it is placed from the rack on the non-anchor squares left of it.
    fn anchor_moves(&mut self, anchor: usize, is_anchor: &[bool]) {
        if anchor > 0 && self.line[anchor - 1] != EMPTY {
            // the run is consumed left-to-right, from its leftmost tile
            let mut run_start = anchor - 1;
            while run_start > 0 && self.line[run_start - 1] != EMPTY {
                run_start -= 1;
            }
            self.start = run_start;
            self.board_run(anchor, run_start, self.index.trie().root());
        } else {
            let limit = (0..anchor)
                .rev()
                .take_while(|&i| self.line[i] == EMPTY && !is_anchor[i])
                .count();
            // a left part of length k occupies the k squares just left of
            // the anchor, and the word starts at its leftmost square
            for k in 0..=limit {
                self.start = anchor - k;
                self.left_parts(anchor, anchor - k, self.index.trie().root());
            }
        }
    }

    /// Consume the tile at `pos`, walking the run left-to-right; once the
    /// square before the anchor is consumed, extend rightwards from it.
    fn board_run(&mut self, anchor: usize, pos: usize, node: &'a TrieNode) {
        let options: Vec<char> = match self.line[pos] {
            WILDCARD => (0..26).map(|li| (b'A' + li as u8) as char).collect(),
            fixed => vec![fixed],
        };
        for letter in options {
            let Some(child) = node.child(letter) else { continue };
            self.word.push(letter);
            self.joker_flags.push(false);
            if pos + 1 == anchor {
                self.extend_right(anchor, child, false);
            } else {
                self.board_run(anchor, pos + 1, child);
            }
            self.joker_flags.pop();
            self.word.pop();
        }
    }

    /// Place a left part from the rack on the squares `pos..anchor`
    /// (paper §3.3.1), choosing its letters in board order so that the
    /// trie walk spells the left part as it reads on the board; once the
    /// square next to the anchor is filled, extend rightwards.
    fn left_parts(&mut self, anchor: usize, pos: usize, node: &'a TrieNode) {
        if pos == anchor {
            self.extend_right(anchor, node, false);
            return;
        }
        for li in 0..26 {
            let letter = (b'A' + li as u8) as char;
            let Some(child) = node.child(letter) else { continue };
            let as_joker = self.rack[li] == 0;
            if as_joker {
                if self.jokers == 0 {
                    continue;
                }
                self.jokers -= 1;
            } else {
                self.rack[li] -= 1;
            }
            self.word.push(letter);
            self.joker_flags.push(as_joker);
            self.placed.push((pos, letter));
            self.left_parts(anchor, pos + 1, child);
            self.placed.pop();
            self.joker_flags.pop();
            self.word.pop();
            if as_joker {
                self.jokers += 1;
            } else {
                self.rack[li] += 1;
            }
        }
    }

    /// Extend the word rightwards from square `i` (paper §3.3.2). A vacant
    /// square ends the word: the move is recorded when the squares before
    /// it already placed a tile; rack tiles are then tried on it, within
    /// its cross-check set. An occupied square is consumed as is.
    fn extend_right(&mut self, i: usize, node: &'a TrieNode, placed: bool) {
        if i == self.line.len() || self.line[i] == EMPTY {
            if placed && node.is_word() {
                self.record();
            }
            if i < self.line.len() {
                self.place_tile(i, node);
            }
            return;
        }
        match self.line[i] {
            // wildcard tile: any letter fits, no tile is placed
            WILDCARD => {
                for li in 0..26 {
                    let letter = (b'A' + li as u8) as char;
                    if let Some(child) = node.child(letter) {
                        self.word.push(letter);
                        self.joker_flags.push(false);
                        self.extend_right(i + 1, child, placed);
                        self.joker_flags.pop();
                        self.word.pop();
                    }
                }
            }
            fixed => {
                if let Some(child) = node.child(fixed) {
                    self.word.push(fixed);
                    self.joker_flags.push(false);
                    self.extend_right(i + 1, child, placed);
                    self.joker_flags.pop();
                    self.word.pop();
                }
            }
        }
    }

    /// Try every rack letter allowed by the cross-check set of the vacant
    /// square `i`, and keep extending to its right.
    fn place_tile(&mut self, i: usize, node: &'a TrieNode) {
        for li in 0..26 {
            if self.cross_mask(i) & (1 << li) == 0 {
                continue;
            }
            let letter = (b'A' + li as u8) as char;
            let Some(child) = node.child(letter) else { continue };
            let as_joker = self.rack[li] == 0;
            if as_joker {
                if self.jokers == 0 {
                    continue;
                }
                self.jokers -= 1;
            } else {
                self.rack[li] -= 1;
            }
            self.word.push(letter);
            self.joker_flags.push(as_joker);
            self.placed.push((i, letter));
            self.extend_right(i + 1, child, true);
            self.placed.pop();
            self.joker_flags.pop();
            self.word.pop();
            if as_joker {
                self.jokers += 1;
            } else {
                self.rack[li] += 1;
            }
        }
    }

    /// Cross-check bitmask of the cell at line position `i`.
    fn cross_mask(&self, i: usize) -> u32 {
        let n = self.grid.size;
        if self.horizontal {
            self.cross[self.line_idx * n + i]
        } else {
            self.cross[i * n + self.line_idx]
        }
    }

    /// Record the play for the word built so far, placed at `self.start`.
    fn record(&mut self) {
        let word: String = self.word.iter().collect();
        let joker_positions: Vec<usize> = self
            .joker_flags
            .iter()
            .enumerate()
            .filter(|&(_, &j)| j)
            .map(|(k, _)| k)
            .collect();
        let placed: Vec<(usize, usize, char)> = self
            .placed
            .iter()
            .map(|&(i, ch)| {
                if self.horizontal {
                    (self.line_idx, i, ch)
                } else {
                    (i, self.line_idx, ch)
                }
            })
            .collect();
        let score = score_play(
            self.grid,
            self.horizontal,
            self.line_idx,
            self.start,
            &self.word,
            &joker_positions,
        );
        let (row, col) = if self.horizontal {
            (self.line_idx, self.start)
        } else {
            (self.start, self.line_idx)
        };
        self.plays.push(Play {
            word,
            score,
            row,
            col,
            horizontal: self.horizontal,
            joker_positions,
            placed,
        });
    }
}

/// The anchors of a line (paper §3.1.2): its empty squares adjacent —
/// vertically or horizontally — to a tile. On an empty board the first
/// word must cover the center square: only the center line has an anchor.
fn line_anchors(grid: &Grid2D, horizontal: bool, line_idx: usize) -> Vec<usize> {
    let n = grid.size;
    if !grid.has_letters() {
        return if line_idx == n / 2 { vec![n / 2] } else { Vec::new() };
    }
    (0..n)
        .filter(|&i| {
            let (r, c) = if horizontal { (line_idx, i) } else { (i, line_idx) };
            grid.is_empty(r, c) && has_tile_neighbour(grid, r, c)
        })
        .collect()
}

/// Does the cell `(r, c)` have a tile right next to it, in any direction?
fn has_tile_neighbour(grid: &Grid2D, r: usize, c: usize) -> bool {
    let n = grid.size as isize;
    [(0isize, -1isize), (0, 1), (-1, 0), (1, 0)]
        .iter()
        .any(|&(dr, dc)| {
            let (rr, cc) = (r as isize + dr, c as isize + dc);
            rr >= 0 && cc >= 0 && rr < n && cc < n && grid.is_letter(rr as usize, cc as usize)
        })
}

/// All legal moves on the board with their scores, sorted by score
/// (descending) then by word: the cross-checks and anchors are computed
/// once, then every anchor generates its moves by a pruned walk of the
/// dictionary trie — the dictionary is never scanned word by word.
pub fn solve_board(grid: &Grid2D, rack: &[char], jokers: usize, index: &WordIndex) -> Vec<Play> {
    let checks = compute_cross_checks(grid, rack, jokers, index);
    let n = grid.size;
    let mut plays = Vec::new();
    for horizontal in [true, false] {
        let cross = if horizontal {
            &checks.for_horizontal
        } else {
            &checks.for_vertical
        };
        for line_idx in 0..n {
            let line = if horizontal {
                grid.row(line_idx)
            } else {
                grid.col(line_idx)
            };
            let anchors = line_anchors(grid, horizontal, line_idx);
            if anchors.is_empty() {
                continue;
            }
            let mut is_anchor = vec![false; n];
            for &a in &anchors {
                is_anchor[a] = true;
            }
            let mut search = LineSearch {
                grid,
                index,
                line: &line,
                line_idx,
                horizontal,
                cross,
                rack: rack_counts(rack),
                jokers,
                word: Vec::new(),
                joker_flags: Vec::new(),
                placed: Vec::new(),
                start: 0,
                plays: Vec::new(),
            };
            for a in anchors {
                search.anchor_moves(a, &is_anchor);
            }
            plays.extend(search.plays);
        }
    }
    plays.sort_unstable_by(|a, b| b.score.cmp(&a.score).then_with(|| a.word.cmp(&b.word)));
    plays
}

/// The maximal contiguous run of occupied cells through `(r, c)` in the
/// direction `(dr, dc)`, excluding `(r, c)` itself.
fn cross_run(
    n: usize,
    cells: &[char],
    r: usize,
    c: usize,
    dr: isize,
    dc: isize,
) -> Vec<(usize, usize)> {
    let mut run = Vec::new();
    for sign in [-1isize, 1] {
        let mut i = 1isize;
        loop {
            let rr = r as isize + dr * sign * i;
            let cc = c as isize + dc * sign * i;
            if rr < 0 || cc < 0 || rr >= n as isize || cc >= n as isize {
                break;
            }
            let (rr, cc) = (rr as usize, cc as usize);
            if cells[rr * n + cc] == EMPTY {
                break;
            }
            run.push((rr, cc));
            i += 1;
        }
    }
    run
}

/// Score a play: the main word plus every perpendicular cross word formed
/// through a newly placed tile. Jokers and board wildcards score 0.
///
/// Premium squares of the standard 15x15 board apply: a letter bonus
/// multiplies the tile newly placed on it, a word bonus multiplies the
/// whole word (several word bonuses stack) — and a premium never applies
/// to a tile already on the board.
///
/// No board copy is needed: a cross word only runs over tiles that were
/// already on the board (the other tiles of the play sit along the word,
/// not across it), so the original grid is read directly.
fn score_play(
    grid: &Grid2D,
    horizontal: bool,
    line_idx: usize,
    start: usize,
    word: &[char],
    joker_positions: &[usize],
) -> u32 {
    let n = grid.size;
    let cell_pos = |k: usize| -> (usize, usize) {
        if horizontal {
            (line_idx, start + k)
        } else {
            (start + k, line_idx)
        }
    };
    /// Value of the word cell `k`: the tile already on the board when there
    /// is one (wildcards score 0), else the placed letter (0 as a joker).
    let cell_value = |k: usize| -> u32 {
        let (r, c) = cell_pos(k);
        match grid.get(r, c) {
            EMPTY => {
                if joker_positions.contains(&k) {
                    0
                } else {
                    get_letter_value(word[k])
                }
            }
            WILDCARD => 0,
            fixed => get_letter_value(fixed),
        }
    };
    /// Premium of word cell `k`, but only when its tile is newly placed:
    /// a tile already on the board never re-triggers its square.
    let placed_premium = |k: usize| -> Option<Premium> {
        let (r, c) = cell_pos(k);
        if grid.get(r, c) == EMPTY {
            premium_at(n, r, c)
        } else {
            None
        }
    };
    let letter_multiplier = |p: Option<Premium>| -> u32 {
        match p {
            Some(Premium::DoubleLetter) => 2,
            Some(Premium::TripleLetter) => 3,
            _ => 1,
        }
    };
    let word_multiplier = |p: Option<Premium>| -> u32 {
        match p {
            Some(Premium::DoubleWord) => 2,
            Some(Premium::TripleWord) => 3,
            _ => 1,
        }
    };
    // main word: letter values with the letter bonuses of the newly placed
    // tiles, times the product of the word bonuses they cover
    let mut letter_total: u32 = 0;
    let mut word_mult: u32 = 1;
    for k in 0..word.len() {
        let premium = placed_premium(k);
        letter_total += cell_value(k) * letter_multiplier(premium);
        word_mult *= word_multiplier(premium);
    }
    let mut total = letter_total * word_mult;
    // cross words through the newly placed tiles, each with the bonuses of
    // the single square it was placed on
    let (dr, dc) = if horizontal {
        (1isize, 0isize)
    } else {
        (0isize, 1isize)
    };
    for k in 0..word.len() {
        let (r, c) = cell_pos(k);
        if grid.get(r, c) != EMPTY {
            continue;
        }
        let run = cross_run(n, &grid.cells, r, c, dr, dc);
        if run.is_empty() {
            continue;
        }
        let premium = placed_premium(k);
        let cross_letters = cell_value(k) * letter_multiplier(premium)
            + run
                .iter()
                .map(|&(rr, cc)| {
                    if grid.get(rr, cc) == WILDCARD {
                        0
                    } else {
                        get_letter_value(grid.get(rr, cc))
                    }
                })
                .sum::<u32>();
        total += cross_letters * word_multiplier(premium);
    }
    total
}

/// Scrabble score of a word, its joker positions scoring 0.
fn word_score(word: &str, joker_positions: &[usize]) -> u32 {
    word.chars()
        .enumerate()
        .filter(|(i, _)| !joker_positions.contains(i))
        .map(|(_, c)| get_letter_value(c))
        .sum()
}

/// Dictionary with the lookup structures needed by the 2D solver.
#[pyclass]
pub struct SolverDictionary {
    index: WordIndex,
}

#[pymethods]
impl SolverDictionary {
    /// Load a dictionary file and build the trie lookup structure.
    #[new]
    pub fn new(dict_path: String) -> PyResult<Self> {
        let words = load_and_validate_dictionary(&dict_path)
            .map_err(|e| PyErr::new::<PyValueError, _>(e.to_string()))?;
        Ok(Self {
            index: WordIndex::new(words),
        })
    }

    /// All words, sorted lexicographically.
    #[getter]
    pub fn words(&self) -> Vec<String> {
        self.index.words().to_vec()
    }

    /// All the words that can be built from `letters` (A-Z, plus `'*'`
    /// jokers), best score first — the rack-only search, walking the
    /// trie with the available letters.
    pub fn find_words(&self, letters: String) -> Vec<ScoredWord> {
        let mut rack = Vec::new();
        let mut jokers = 0;
        for c in letters.to_uppercase().chars() {
            if c == WILDCARD {
                jokers += 1;
            } else if c.is_ascii_uppercase() {
                rack.push(c);
            }
        }
        let mut results: Vec<ScoredWord> = self
            .index
            .find_words(&rack, jokers)
            .into_iter()
            .map(|(word, joker_positions)| {
                let score = word_score(&word, &joker_positions);
                ScoredWord::new(word, score, joker_positions)
            })
            .collect();
        results.sort_unstable_by(|a, b| b.score.cmp(&a.score));
        results
    }

    /// All the radicals that can be built from `letters` (A-Z) with at most
    /// `jokers` wildcards: every sequence the player can assemble that at
    /// least one dictionary word starts with.
    pub fn find_radicals(&self, letters: String, jokers: usize) -> PyResult<Vec<String>> {
        let rack = parse_rack(&letters).map_err(|e| PyErr::new::<PyValueError, _>(e))?;
        Ok(self.index.find_radicals(&rack, jokers))
    }

    /// All the words having `radical` as their fixed letters, best score
    /// first: `radical` is a board window — letters `A`-`Z` must appear at
    /// their index, `'+'` cells are free slots filled from `letters` (with
    /// `jokers` wildcards), `'*'` cells are wildcard tiles.
    pub fn find_words_matching(
        &self,
        radical: String,
        letters: String,
        jokers: usize,
    ) -> PyResult<Vec<ScoredWord>> {
        let radical = parse_radical(&radical).map_err(|e| PyErr::new::<PyValueError, _>(e))?;
        let rack = parse_rack(&letters).map_err(|e| PyErr::new::<PyValueError, _>(e))?;
        let mut results: Vec<ScoredWord> = self
            .index
            .find_words_matching(&radical, &rack, jokers)
            .into_iter()
            .map(|(word, joker_positions)| {
                let score = word_score(&word, &joker_positions);
                ScoredWord::new(word, score, joker_positions)
            })
            .collect();
        results.sort_unstable_by(|a, b| b.score.cmp(&a.score));
        Ok(results)
    }

    /// Does the dictionary contain `word`? (one walk of the trie)
    pub fn is_word(&self, word: String) -> bool {
        self.index.is_word(&word.to_uppercase())
    }

    /// Does at least one dictionary word start with `prefix`? (one walk of
    /// the trie)
    pub fn has_prefix(&self, prefix: String) -> bool {
        self.index.has_prefix(&prefix.to_uppercase())
    }

    /// Empty positions of `line` adjacent to at least one tile
    /// (in `"++AB+C++"`: `[1, 4, 6]`).
    #[staticmethod]
    pub fn adjacent_positions(line: String) -> Vec<usize> {
        adjacent_positions(&line.chars().collect::<Vec<_>>())
    }

    /// Split a grid string (lines joined by `separator`) into its rows.
    #[staticmethod]
    pub fn parse_grid(grid: String, separator: char) -> PyResult<Vec<String>> {
        let g = Grid2D::parse(&grid, separator)
            .map_err(|e| PyErr::new::<PyValueError, _>(e))?;
        Ok(g.to_rows())
    }

    /// One-letter placing investigation: the two anchor grids of
    /// `2D_SOLVER.md`, as `(horizontal, vertical)` — the letters placeable
    /// in each cell according to the row check (constraining vertical words)
    /// and according to the column check (constraining horizontal words).
    pub fn one_letter_placements(
        &self,
        grid: String,
        separator: char,
        rack: String,
        jokers: usize,
    ) -> PyResult<(Vec<Vec<String>>, Vec<Vec<String>>)> {
        let (g, rack) = parse_grid_and_rack(&grid, separator, &rack)?;
        let checks = compute_cross_checks(&g, &rack, jokers, &self.index);
        let anchors = checks.anchor_grids(&g, &rack, jokers);
        Ok((anchors.horizontal, anchors.vertical))
    }

    /// The one-letter investigation rendered as the two text grids of
    /// `2D_SOLVER.md`.
    pub fn render_placements(
        &self,
        grid: String,
        separator: char,
        rack: String,
        jokers: usize,
    ) -> PyResult<String> {
        let (g, rack) = parse_grid_and_rack(&grid, separator, &rack)?;
        let checks = compute_cross_checks(&g, &rack, jokers, &self.index);
        let anchors = checks.anchor_grids(&g, &rack, jokers);
        Ok(render_anchor_grids(&g, &anchors))
    }

    /// Full resolution: every playable word with its score (premium squares
    /// of the standard 15x15 board included), best first.
    pub fn find_plays(
        &self,
        grid: String,
        separator: char,
        rack: String,
        jokers: usize,
    ) -> PyResult<Vec<Play>> {
        let (g, rack) = parse_grid_and_rack(&grid, separator, &rack)?;
        Ok(solve_board(&g, &rack, jokers, &self.index))
    }
}

/// Parse the grid and rack arguments shared by the board methods.
fn parse_grid_and_rack(
    grid: &str,
    separator: char,
    rack: &str,
) -> Result<(Grid2D, Vec<char>), PyErr> {
    let g = Grid2D::parse(grid, separator).map_err(|e| PyErr::new::<PyValueError, _>(e))?;
    let rack = parse_rack(rack).map_err(|e| PyErr::new::<PyValueError, _>(e))?;
    Ok((g, rack))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = "+++I+|+HAL+|+AH++|+++++|+++++";

    fn test_index() -> WordIndex {
        WordIndex::new(vec![
            "HAL".to_string(),
            "HAT".to_string(),
            "HALO".to_string(),
            "IL".to_string(),
            "ILL".to_string(),
            "LIT".to_string(),
            "TOTO".to_string(),
            "LO".to_string(),
            "TO".to_string(),
            "LA".to_string(),
            "LE".to_string(),
            "JE".to_string(),
            "TU".to_string(),
        ])
    }

    fn spec_index() -> WordIndex {
        // the dictionary of 2D_SOLVER.md
        WordIndex::new(vec![
            "ABAC".to_string(),
            "BAC".to_string(),
            "BADE".to_string(),
            "BEC".to_string(),
            "CAB".to_string(),
            "ABC".to_string(),
            "AA".to_string(),
            "AB".to_string(),
        ])
    }

    fn example_grid() -> Grid2D {
        Grid2D::parse(EXAMPLE, '|').unwrap()
    }

    fn spec_grid() -> Grid2D {
        // the 5x5 example of 2D_SOLVER.md
        Grid2D::parse("+++A+|+ABAC|+AA++|++C++|+++++", '|').unwrap()
    }

    fn rack(s: &str) -> Vec<char> {
        parse_rack(s).unwrap()
    }

    fn anchor_grids(
        grid: &Grid2D,
        rack: &[char],
        jokers: usize,
        index: &WordIndex,
    ) -> AnchorGrids {
        compute_cross_checks(grid, rack, jokers, index).anchor_grids(grid, rack, jokers)
    }

    #[test]
    fn test_parse_rack() {
        assert_eq!(rack("olt"), vec!['L', 'O', 'T']);
        // duplicates are kept: two A's can be used in the same word
        assert_eq!(rack("aab"), vec!['A', 'A', 'B']);
        assert!(parse_rack("AB*").is_err());
        assert!(parse_rack("A1").is_err());
        assert!(parse_rack("").unwrap().is_empty());
    }

    #[test]
    fn test_parse_radical() {
        assert_eq!(parse_radical("aB+c").unwrap(), vec!['A', 'B', '+', 'C']);
        assert_eq!(parse_radical("+*+").unwrap(), vec!['+', '*', '+']);
        assert!(parse_radical("AB-1").is_err());
        assert!(parse_radical("ab?").is_err());
    }

    #[test]
    fn test_candidate_letters() {
        assert_eq!(candidate_letters(&rack("LTOL"), 0), vec!['L', 'O', 'T']);
        let c = candidate_letters(&rack("LT"), 2);
        assert_eq!(c.len(), 26);
        assert_eq!(c[0], 'A');
        assert_eq!(c[25], 'Z');
    }

    #[test]
    fn test_segment_at() {
        let line: Vec<char> = "++AB+C++".chars().collect();
        assert_eq!(segment_at(&line, 1, 'X'), vec!['X', 'A', 'B']);
        assert_eq!(segment_at(&line, 4, 'X'), vec!['A', 'B', 'X', 'C']);
        assert_eq!(segment_at(&line, 6, 'X'), vec!['C', 'X']);
        let empty: Vec<char> = "+++++".chars().collect();
        assert_eq!(segment_at(&empty, 2, 'X'), vec!['X']);
    }

    #[test]
    fn test_cross_checks_masks() {
        let idx = spec_index();
        let g = spec_grid();
        let checks = compute_cross_checks(&g, &rack("ABCDE"), 0, &idx);
        // vertical word at (0, 2): the row segment is ?A, so AA fits
        assert_eq!(checks.for_vertical[0 * 5 + 2], 1 << (b'A' - b'A'));
        // vertical word at (0, 4): the row segment is A?, so AA or AB fit
        assert_eq!(
            checks.for_vertical[0 * 5 + 4],
            (1 << (b'A' - b'A')) | (1 << (b'B' - b'A'))
        );
        // horizontal word at (0, 2): the column segment is ?BAC, so ABAC
        assert_eq!(checks.for_horizontal[0 * 5 + 2], 1 << (b'A' - b'A'));
        // (4, 4): no perpendicular neighbour, any letter fits
        assert_eq!(checks.for_horizontal[4 * 5 + 4], ANY_LETTER);
    }

    #[test]
    fn test_anchor_grids_match_spec_example() {
        let idx = spec_index();
        let g = spec_grid();
        let a = anchor_grids(&g, &rack("ABCDE"), 0, &idx);
        // horizontal anchors (row check), as in 2D_SOLVER.md:
        // + +  (A) A (A|B)
        // ! A   B  A C
        // ! A   A  ! +
        // + !   C  ! +
        // + +   +  + +
        assert_eq!(a.horizontal[0][2], "A");
        assert_eq!(a.horizontal[0][4], "AB");
        assert_eq!(a.horizontal[1][0], "");
        assert_eq!(a.horizontal[2][0], "");
        assert_eq!(a.horizontal[2][3], "");
        assert_eq!(a.horizontal[3][1], "");
        assert_eq!(a.horizontal[3][3], "");
        // cells not adjacent in their row are not horizontal anchors
        assert_eq!(a.horizontal[0][0], "");
        assert_eq!(a.horizontal[2][4], "");
        // vertical anchors (column check), as in 2D_SOLVER.md:
        // + !  (A) A !
        // + A   B  A C
        // + A   A  ! !
        // + !   C  + +
        // + +   !  + +
        assert_eq!(a.vertical[0][1], "");
        assert_eq!(a.vertical[0][2], "A");
        assert_eq!(a.vertical[0][4], "");
        assert_eq!(a.vertical[2][3], "");
        assert_eq!(a.vertical[2][4], "");
        assert_eq!(a.vertical[3][1], "");
        assert_eq!(a.vertical[4][2], "");
        // cells not adjacent in their column are not vertical anchors
        assert_eq!(a.vertical[1][0], "");
        assert_eq!(a.vertical[3][3], "");
    }

    #[test]
    fn test_anchor_grids_direction_split() {
        // the split matters: L below the HA column is a valid *vertical*
        // anchor (HAL/HAT exist) but not a horizontal one (row 3 is empty)
        let idx = test_index();
        let g = example_grid();
        let a = anchor_grids(&g, &rack("LTO"), 0, &idx);
        assert_eq!(a.horizontal[3][1], "");
        assert_eq!(a.vertical[3][1], "LT");
        // symmetrically, L right of the IL column is a valid *horizontal*
        // anchor (ILL exists) but not a vertical one (AHL is not a word)
        assert_eq!(a.horizontal[2][3], "");
        assert_eq!(a.vertical[2][3], "L");
        // top right: L after the I (IL exists; IT is not a dictionary word,
        // so the exact-word check of the spec rejects T)
        assert_eq!(a.horizontal[0][4], "L");
        // one step behind: O extends HAL into HALO
        assert_eq!(a.horizontal[1][4], "O");
    }

    #[test]
    fn test_anchor_grids_joker_allows_any_letter() {
        let idx = test_index();
        let g = example_grid();
        // without jokers and with an empty rack, nothing is placeable
        let a0 = anchor_grids(&g, &rack(""), 0, &idx);
        assert!(a0
            .horizontal
            .iter()
            .flatten()
            .chain(a0.vertical.iter().flatten())
            .all(|s| s.is_empty()));
        // with a joker, any letter fitting the segment works, even with an
        // empty rack: HALO exists, so O is placeable at (1, 4)
        let a1 = anchor_grids(&g, &rack(""), 1, &idx);
        assert_eq!(a1.horizontal[1][4], "O");
        assert_eq!(a1.horizontal[0][4], "L");
    }

    #[test]
    fn test_anchor_grids_empty_board_center() {
        let idx = test_index();
        let g = Grid2D::parse("+++++|+++++|+++++|+++++|+++++", '|').unwrap();
        let a = anchor_grids(&g, &rack("IL"), 0, &idx);
        assert_eq!(a.horizontal[2][2], "IL");
        assert_eq!(a.vertical[2][2], "IL");
        for (grid, name) in [(a.horizontal, "horizontal"), (a.vertical, "vertical")] {
            assert_eq!(
                grid.iter().flatten().filter(|s| !s.is_empty()).count(),
                1,
                "{name} grid should only mark the center"
            );
        }
    }

    #[test]
    fn test_line_anchors() {
        // anchors are the empty squares adjacent to a tile in ANY
        // direction, so parallel plays are found too: (3, 0) and (3, 1)
        // of the bottom line sit below the A of the third line
        let g = example_grid();
        // line 0 ('+++I+'): (0, 1) sits above the H of '+HAL+'
        assert_eq!(line_anchors(&g, true, 0), vec![1, 2, 4]);
        assert_eq!(line_anchors(&g, true, 3), vec![1, 2]);
        assert_eq!(line_anchors(&g, false, 1), vec![0, 3]);
        // empty board: only the center line has an anchor
        let empty = Grid2D::parse("+++++|+++++|+++++|+++++|+++++", '|').unwrap();
        assert_eq!(line_anchors(&empty, true, 2), vec![2]);
        assert!(line_anchors(&empty, true, 0).is_empty());
        assert!(line_anchors(&empty, false, 4).is_empty());
    }

    #[test]
    fn test_solve_board_finds_spec_plays() {
        let idx = test_index();
        let g = example_grid();
        let plays = solve_board(&g, &rack("ILTO"), 0, &idx);
        let find = |word: &str, row: usize, col: usize, horizontal: bool| {
            plays
                .iter()
                .find(|p| {
                    p.word == word && p.row == row && p.col == col && p.horizontal == horizontal
                })
                .unwrap_or_else(|| panic!("missing play {word} at ({row},{col})"))
        };
        // HALO extends HAL horizontally: H+A+L+O = 7
        assert_eq!(find("HALO", 1, 1, true).score, 7);
        // HAL extends the HA column vertically: H+A+L = 6
        assert_eq!(find("HAL", 1, 1, false).score, 6);
        // IL after the I on the top line: I+L = 2
        assert_eq!(find("IL", 0, 3, true).score, 2);
        // IL on the bottom line: I+L = 2 plus the cross word HAL = 6
        let il_bottom = find("IL", 3, 0, true);
        assert_eq!(il_bottom.score, 8);
        assert_eq!(il_bottom.placed, vec![(3, 0, 'I'), (3, 1, 'L')]);
        // LIT is not playable on the top line: LAH does not exist there
        // (consistency check between lines and columns)
        assert!(!plays.iter().any(|p| p.word == "LIT" && p.row == 0));
        // sorted by score descending
        let scores: Vec<u32> = plays.iter().map(|p| p.score).collect();
        let mut sorted = scores.clone();
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        assert_eq!(scores, sorted);
    }

    #[test]
    fn test_solve_board_spec_example() {
        // the full resolution of the 2D_SOLVER.md example: placing an 'A'
        // at (0, 2) forms AA horizontally and ABAC vertically (both plays
        // score AA + ABAC = 10), and the anchor at (3, 3) — adjacent to
        // the C of the fourth line — completes CAB twice. The previous
        // line-scan approach missed both CAB plays: they connect through
        // an incorporated tile, not through a one-letter anchor.
        let idx = spec_index();
        let g = spec_grid();
        let plays = solve_board(&g, &rack("ABCDE"), 0, &idx);
        assert_eq!(plays.len(), 4, "plays: {plays:?}");
        assert_eq!(plays[0].word, "AA");
        assert!(plays[0].horizontal);
        assert_eq!((plays[0].row, plays[0].col), (0, 2));
        assert_eq!(plays[0].placed, vec![(0, 2, 'A')]);
        assert_eq!(plays[0].score, 10);
        assert_eq!(plays[1].word, "ABAC");
        assert!(!plays[1].horizontal);
        assert_eq!((plays[1].row, plays[1].col), (0, 2));
        assert_eq!(plays[1].placed, vec![(0, 2, 'A')]);
        assert_eq!(plays[1].score, 10);
        // CAB on the fourth line: the C is already there, the cross words
        // AA (through the A) and none (through the B) are legal
        let cab_h = &plays[2];
        assert_eq!(cab_h.word, "CAB");
        assert!(cab_h.horizontal);
        assert_eq!((cab_h.row, cab_h.col), (3, 2));
        assert_eq!(cab_h.placed, vec![(3, 3, 'A'), (3, 4, 'B')]);
        assert_eq!(cab_h.score, 7);
        // CAB down the last column: the C is already there
        let cab_v = &plays[3];
        assert_eq!(cab_v.word, "CAB");
        assert!(!cab_v.horizontal);
        assert_eq!((cab_v.row, cab_v.col), (1, 4));
        assert_eq!(cab_v.placed, vec![(2, 4, 'A'), (3, 4, 'B')]);
        assert_eq!(cab_v.score, 7);
    }

    #[test]
    fn test_solve_board_spec_example_bac_blocked_by_cross_word() {
        // BAC on line 0 would need BBAC (or CBAC) to exist vertically:
        // the cross-checks at (0, 2) only allow A
        let idx = spec_index();
        let g = spec_grid();
        let plays = solve_board(&g, &rack("ABCDE"), 0, &idx);
        assert!(!plays.iter().any(|p| p.word == "BAC"));
        assert!(!plays.iter().any(|p| p.word == "CAB" && p.row == 0));
    }

    #[test]
    fn test_solve_board_spec_example_joker() {
        // with a joker and an empty rack, the A at (0, 2) is still the only
        // move, but the joker scores 0: AA = 1 (joker) + 1 (existing A),
        // cross word ABAC = 8
        let idx = spec_index();
        let g = spec_grid();
        let plays = solve_board(&g, &rack(""), 1, &idx);
        assert_eq!(plays.len(), 2);
        // AA: main = 1 (the joker scores 0, the existing A scores 1),
        // cross ABAC = 7 (the joker A scores 0, B+A+C = 7)
        assert_eq!(plays[0].word, "AA");
        assert_eq!(plays[0].score, 8);
        // ABAC: main = 7 (joker 0 + B+A+C), cross AA = 1 (joker 0 + A 1)
        assert_eq!(plays[1].word, "ABAC");
        assert_eq!(plays[1].score, 8);
        assert!(plays.iter().all(|p| p.joker_positions == vec![0]));
    }

    #[test]
    fn test_solve_board_lo_with_jokers() {
        // TOTO down the right column is NOT playable: the T at (0, 4) would
        // form the cross word IT, which is not a dictionary word. LO is: the
        // L at (0, 4) forms IL, the O at (1, 4) extends HAL into HALO.
        let idx = test_index();
        let g = example_grid();
        let plays = solve_board(&g, &rack("LO"), 0, &idx);
        assert!(!plays
            .iter()
            .any(|p| p.word == "TOTO" && !p.horizontal && p.col == 4));
        let lo = plays
            .iter()
            .find(|p| p.word == "LO" && !p.horizontal && p.row == 0 && p.col == 4)
            .expect("LO should be playable vertically from (0,4)");
        // main word LO = 2, cross words IL = 2 and HALO = 7
        assert_eq!(lo.score, 11);
        assert!(lo.joker_positions.is_empty());
        // same play from an empty rack with two jokers: both letters score 0
        let joker_plays = solve_board(&g, &rack(""), 2, &idx);
        let lo = joker_plays
            .iter()
            .find(|p| p.word == "LO" && !p.horizontal && p.row == 0 && p.col == 4)
            .expect("LO should be playable with two jokers");
        assert_eq!(lo.joker_positions, vec![0, 1]);
        // main word = 0, cross words IL = 1 (the L is a joker) and
        // HALO = 6 (the O is a joker)
        assert_eq!(lo.score, 7);
    }

    #[test]
    fn test_solve_board_board_run_left_of_anchor() {
        // the anchor (1, 4) has the HAL run to its left: HALO is completed
        // by the single O placed at the anchor, the run being consumed as
        // is — and no play may stop between H, A, L and the new tile
        let idx = test_index();
        let g = example_grid();
        let plays = solve_board(&g, &rack("ILTO"), 0, &idx);
        let halo = plays
            .iter()
            .find(|p| p.word == "HALO" && p.row == 1 && p.col == 1 && p.horizontal)
            .expect("HALO should be playable on line 1");
        assert_eq!(halo.placed, vec![(1, 4, 'O')]);
        // the run "AH" above the H of the third line is not a prefix of
        // any word: no play through the anchor (3, 2)
        assert!(!plays.iter().any(|p| p.row == 3 && p.col == 2));
    }

    #[test]
    fn test_solve_board_empty_board_center_rule() {
        let idx = test_index();
        let g = Grid2D::parse("+++++|+++++|+++++|+++++|+++++", '|').unwrap();
        let plays = solve_board(&g, &rack("IL"), 0, &idx);
        assert!(!plays.is_empty());
        assert!(plays.iter().all(|p| p.word == "IL"));
        // every play covers the center cell (2, 2)
        for p in &plays {
            let covers_center = if p.horizontal {
                p.row == 2 && p.col <= 2 && 2 < p.col + p.word.len()
            } else {
                p.col == 2 && p.row <= 2 && 2 < p.row + p.word.len()
            };
            assert!(covers_center, "play {:?} does not cover the center", p);
        }
    }

    #[test]
    fn test_solve_board_no_duplicates() {
        let idx = test_index();
        let g = example_grid();
        let plays = solve_board(&g, &rack("ILTO"), 0, &idx);
        let keys: HashSet<(bool, usize, usize, String)> = plays
            .iter()
            .map(|p| (p.horizontal, p.row, p.col, p.word.clone()))
            .collect();
        assert_eq!(keys.len(), plays.len());
    }

    #[test]
    fn test_word_score() {
        // joker positions score 0
        assert_eq!(word_score("ABAC", &[]), 8);
        assert_eq!(word_score("ABAC", &[2]), 7);
        assert_eq!(word_score("AA", &[1]), 1);
    }

    #[test]
    fn test_score_play_wildcard_and_joker_score_zero() {
        // row 0 is "A*+": a word placed over it has the wildcard in the middle
        let g = Grid2D::parse("A*+|+++|+++", '|').unwrap();
        let word: Vec<char> = "AIL".chars().collect();
        // A = 1, wildcard = 0, L = 1
        assert_eq!(score_play(&g, true, 0, 0, &word, &[]), 2);
        // with the L played as a joker, only A scores
        assert_eq!(score_play(&g, true, 0, 0, &word, &[2]), 1);
    }

    /// An empty 15x15 board, the size carrying the premium squares.
    fn empty15() -> Grid2D {
        Grid2D::parse(&vec!["+".repeat(15); 15].join("|"), '|').unwrap()
    }

    /// An empty 15x15 board with a single tile at `(r, c)`.
    fn board15_with(r: usize, c: usize, tile: char) -> Grid2D {
        let mut rows = vec!["+".repeat(15); 15];
        let mut row: Vec<char> = rows[r].chars().collect();
        row[c] = tile;
        rows[r] = row.into_iter().collect();
        Grid2D::parse(&rows.join("|"), '|').unwrap()
    }

    #[test]
    fn test_score_play_premium_squares_15x15() {
        let g = empty15();
        let ab: Vec<char> = "AB".chars().collect();
        // plain squares: no bonus
        assert_eq!(score_play(&g, true, 5, 6, &ab, &[]), 4);
        // the center (7, 7) is a double word: (1 + 3) * 2
        assert_eq!(score_play(&g, true, 7, 6, &ab, &[]), 8);
        assert_eq!(score_play(&g, true, 7, 7, &ab, &[]), 8);
        assert_eq!(score_play(&g, false, 7, 6, &ab, &[]), 8);
        // the corner (0, 0) is a triple word: (1 + 3) * 3
        assert_eq!(score_play(&g, true, 0, 0, &ab, &[]), 12);
        // (0, 3) is a double letter: only the A is doubled
        assert_eq!(score_play(&g, true, 0, 3, &ab, &[]), 5);
        // (1, 5) is a triple letter: only the A is tripled
        assert_eq!(score_play(&g, true, 1, 5, &ab, &[]), 6);
        // (1, 1) is a double word
        assert_eq!(score_play(&g, true, 1, 1, &ab, &[]), 8);
    }

    #[test]
    fn test_score_play_word_bonus_and_letter_bonus_combine() {
        let g = empty15();
        // ABAC on row 0 from (0, 0): the triple word at the corner multiplies
        // the whole word and the double letter at (0, 3) doubles the C:
        // (1 + 3 + 1 + 3*2) * 3
        let abac: Vec<char> = "ABAC".chars().collect();
        assert_eq!(score_play(&g, true, 0, 0, &abac, &[]), 33);
    }

    #[test]
    fn test_score_play_board_tile_never_retriggers_premium() {
        // the A on the triple-word corner is already on the board: the play
        // AB over it scores plain 1 + 3 = 4, not (1 + 3) * 3
        let g = board15_with(0, 0, 'A');
        let ab: Vec<char> = "AB".chars().collect();
        assert_eq!(score_play(&g, true, 0, 0, &ab, &[]), 4);
    }

    #[test]
    fn test_score_play_cross_word_premiums() {
        // B at (6, 5); AC on row 5 from (5, 5): the main word gets the triple
        // letter on its A (3 + 3) and the cross word AB through that A gets
        // the same letter bonus (3 + 3)
        let g = board15_with(6, 5, 'B');
        let ac: Vec<char> = "AC".chars().collect();
        assert_eq!(score_play(&g, true, 5, 5, &ac, &[]), 12);
        // B at (1, 7); AC on row 0 from (0, 7): the triple word multiplies
        // both the main word (1 + 3) * 3 and the cross word AB (1 + 3) * 3
        let g = board15_with(1, 7, 'B');
        assert_eq!(score_play(&g, true, 0, 7, &ac, &[]), 24);
    }

    #[test]
    fn test_score_play_joker_on_premium() {
        let g = empty15();
        let ab: Vec<char> = "AB".chars().collect();
        // the joker on the double word scores 0, but the word bonus applies
        assert_eq!(score_play(&g, true, 7, 6, &ab, &[1]), 2);
        assert_eq!(score_play(&g, true, 7, 6, &ab, &[0, 1]), 0);
        // a joker on a double letter: 0 * 2 = 0
        assert_eq!(score_play(&g, true, 0, 3, &ab, &[0]), 3);
    }

    #[test]
    fn test_solve_board_15x15_center_is_double_word() {
        let idx = spec_index();
        let g = empty15();
        let plays = solve_board(&g, &rack("AB"), 0, &idx);
        // every play must cover the center (7, 7), a double-word square
        assert_eq!(plays.len(), 4);
        assert!(plays.iter().all(|p| p.word == "AB" && p.score == 8));
    }

    #[test]
    fn test_solve_board_15x15_premiums_on_new_tiles() {
        let idx = spec_index();
        // C at (7, 2): playing AB at (7, 0) spells ABC with the A on the
        // triple-word square (7, 0) — (1 + 3 + 3) * 3 = 21
        let g = board15_with(7, 2, 'C');
        let plays = solve_board(&g, &rack("AB"), 0, &idx);
        let abc = plays
            .iter()
            .find(|p| p.word == "ABC" && p.row == 7 && p.col == 0 && p.horizontal)
            .expect("ABC at (7, 0)");
        assert_eq!(abc.score, 21);
        assert_eq!(abc.placed, vec![(7, 0, 'A'), (7, 1, 'B')]);
        // CAB completed right of the C: the new A lands on the double letter
        // (7, 3) — 3 + 2*1 + 3 = 8
        let cab = plays
            .iter()
            .find(|p| p.word == "CAB" && p.row == 7 && p.col == 2 && p.horizontal)
            .expect("CAB at (7, 2)");
        assert_eq!(cab.score, 8);
        assert_eq!(cab.placed, vec![(7, 3, 'A'), (7, 4, 'B')]);
    }

    #[test]
    fn test_cross_run() {
        // 4x4 grid, row-major, with H at (1, 1) and A at (2, 1)
        let cells: Vec<char> = "++++|+H++|+A++|++++"
            .split('|')
            .flat_map(|r| r.chars())
            .collect();
        let run = cross_run(4, &cells, 0, 1, 1, 0);
        assert_eq!(run, vec![(1, 1), (2, 1)]);
        let run = cross_run(4, &cells, 0, 0, 1, 0);
        assert!(run.is_empty());
        let run = cross_run(4, &cells, 1, 1, 0, 1);
        assert!(run.is_empty());
    }

    #[test]
    fn test_render_anchor_grids_spec_example() {
        let idx = spec_index();
        let g = spec_grid();
        let a = anchor_grids(&g, &rack("ABCDE"), 0, &idx);
        let rendered = render_anchor_grids(&g, &a);
        let mut sections = rendered.split("\n\n");
        let h = sections.next().unwrap();
        let v = sections.next().unwrap();
        assert!(h.starts_with("horizontal anchors (to form vertical words)"));
        assert!(v.starts_with("vertical anchors (to form horizontal words)"));
        let h_lines: Vec<&str> = h.lines().skip(1).collect();
        let v_lines: Vec<&str> = v.lines().skip(1).collect();
        assert_eq!(h_lines.len(), 5);
        assert_eq!(v_lines.len(), 5);
        assert_eq!(h_lines[0], "+ + (A) A (A|B)");
        assert_eq!(h_lines[1], "! A B A C");
        assert_eq!(h_lines[2], "! A A ! +");
        assert_eq!(h_lines[3], "+ ! C ! +");
        assert_eq!(v_lines[0], "+ ! (A) A !");
        assert_eq!(v_lines[2], "+ A A ! !");
        assert_eq!(v_lines[4], "+ + ! + +");
    }
}

#[cfg(test)]
mod bruteforce {
    use super::*;

    /// Independent reference: try every dictionary word at every position
    /// and keep the placements satisfying all the scrabble rules.
    fn legal_plays(
        grid: &Grid2D,
        rack: &[char],
        jokers: usize,
        index: &WordIndex,
    ) -> Vec<(String, usize, usize, bool)> {
        let n = grid.size;
        let mut counts = rack_counts(rack);
        let mut out = Vec::new();
        for word in index.words() {
            let letters: Vec<char> = word.chars().collect();
            for horizontal in [true, false] {
                for r in 0..n {
                    for c in 0..n {
                        let end = if horizontal { c + letters.len() } else { r + letters.len() };
                        if end > n {
                            continue;
                        }
                        if fits(grid, &letters, r, c, horizontal, &mut counts, jokers, index) {
                            out.push((word.to_string(), r, c, horizontal));
                        }
                    }
                }
            }
        }
        out.sort();
        out
    }

    /// Is the word legal at (r, c) in the given direction?
    fn fits(
        grid: &Grid2D,
        letters: &[char],
        r: usize,
        c: usize,
        horizontal: bool,
        counts: &mut [usize; 26],
        jokers: usize,
        index: &WordIndex,
    ) -> bool {
        let n = grid.size;
        let at = |k: usize| -> (usize, usize) {
            if horizontal { (r, c + k) } else { (r + k, c) }
        };
        // the word must be the maximal contiguous run through its cells
        let (br, bc) = at(0);
        let (er, ec) = at(letters.len() - 1);
        let before = if horizontal {
            (br, bc.wrapping_sub(1))
        } else {
            (br.wrapping_sub(1), bc)
        };
        let after = if horizontal { (er, ec + 1) } else { (er + 1, ec) };
        let inside = |rr: usize, cc: usize| rr < n && cc < n;
        if before.0 < n && before.1 < n && grid.get(before.0, before.1) != EMPTY {
            return false;
        }
        if inside(after.0, after.1) && grid.get(after.0, after.1) != EMPTY {
            return false;
        }
        // board letters must match, empty cells are filled from the rack
        let mut need = [0usize; 26];
        let mut placed = 0usize;
        for (k, &letter) in letters.iter().enumerate() {
            let (rr, cc) = at(k);
            match grid.get(rr, cc) {
                EMPTY => {
                    need[(letter as u8 - b'A') as usize] += 1;
                    placed += 1;
                }
                WILDCARD => {}
                fixed if fixed == letter => {}
                _ => return false,
            }
        }
        if placed == 0 {
            return false;
        }
        // the placed tiles must exist on the rack (jokers fill the gaps)
        let mut jokers_needed = 0;
        for li in 0..26 {
            jokers_needed += need[li].saturating_sub(counts[li]);
        }
        if jokers_needed > jokers {
            return false;
        }
        // connection: cover the center on an empty board, otherwise touch
        // a tile — by incorporating one, or next to a placed tile
        if !grid.has_letters() {
            let (cr, cc) = grid.center();
            let covers = if horizontal {
                r == cr && c <= cc && cc < c + letters.len()
            } else {
                c == cc && r <= cr && cr < r + letters.len()
            };
            if !covers {
                return false;
            }
        } else {
            let touches = (0..letters.len()).any(|k| {
                let (rr, cc) = at(k);
                match grid.get(rr, cc) {
                    EMPTY => has_tile_neighbour(grid, rr, cc),
                    _ => true,
                }
            });
            if !touches {
                return false;
            }
        }
        // every cross word through a placed tile must be a dictionary word
        for k in 0..letters.len() {
            let (rr, cc) = at(k);
            if grid.get(rr, cc) != EMPTY {
                continue;
            }
            let line = if horizontal { grid.col(cc) } else { grid.row(rr) };
            let p = if horizontal { rr } else { cc };
            let segment = segment_at(&line, p, letters[k]);
            // a lone tile forms no cross word: only longer segments
            // must match a dictionary word
            if segment.len() > 1 && !index.matches_pattern(&segment) {
                return false;
            }
        }
        true
    }

    /// Simple deterministic pseudo-random board for the differential test.
    fn random_board(seed: u64, n: usize) -> Grid2D {
        let mut state = seed;
        let mut cell = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((state >> 33) % 100) as usize
        };
        let mut rows = Vec::new();
        for _ in 0..n {
            let row: String = (0..n)
                .map(|_| match cell() {
                    0..=15 => '+',
                    16..=21 => 'A',
                    22..=24 => 'B',
                    25..=27 => 'C',
                    28 => 'D',
                    29 => 'E',
                    _ => '*',
                })
                .collect();
            rows.push(row);
        }
        Grid2D::parse(&rows.join("|"), '|').unwrap()
    }

    #[test]
    fn test_solve_board_matches_bruteforce() {
        let idx = WordIndex::new(vec![
            "ABAC".to_string(),
            "BAC".to_string(),
            "BADE".to_string(),
            "BEC".to_string(),
            "CAB".to_string(),
            "ABC".to_string(),
            "AA".to_string(),
            "AB".to_string(),
            "AC".to_string(),
            "EB".to_string(),
            "BA".to_string(),
            "DE".to_string(),
        ]);
        let racks = ["ABCDE", "AAB", "ABC", "EE", "ABCD"];
        let mut checked = 0;
        for seed in 0..40u64 {
            let grid = random_board(seed, 5);
            for &rack in &racks {
                for jokers in [0usize, 1] {
                    let rack = parse_rack(rack).unwrap();
                    let expected = legal_plays(&grid, &rack, jokers, &idx);
                    let mut found: Vec<(String, usize, usize, bool)> =
                        solve_board(&grid, &rack, jokers, &idx)
                            .into_iter()
                            .map(|p| (p.word, p.row, p.col, p.horizontal))
                            .collect();
                    found.sort();
                    assert_eq!(
                        found, expected,
                        "board {} rack {:?} jokers {jokers}",
                        grid.to_rows().join("|"),
                        rack
                    );
                    checked += 1;
                }
            }
        }
        // the two example grids of the docs, and the empty board
        for grid in [
            Grid2D::parse("+++A+|+ABAC|+AA++|++C++|+++++", '|').unwrap(),
            Grid2D::parse("+++I+|+HAL+|+AH++|+++++|+++++", '|').unwrap(),
            Grid2D::parse("+++++|+++++|+++++|+++++|+++++", '|').unwrap(),
        ] {
            for &rack in &racks {
                let rack = parse_rack(rack).unwrap();
                for jokers in [0usize, 1] {
                    let expected = legal_plays(&grid, &rack, jokers, &idx);
                    let mut found: Vec<(String, usize, usize, bool)> =
                        solve_board(&grid, &rack, jokers, &idx)
                            .into_iter()
                            .map(|p| (p.word, p.row, p.col, p.horizontal))
                            .collect();
                    found.sort();
                    assert_eq!(found, expected, "grid {}", grid.to_rows().join("|"));
                    checked += 1;
                }
            }
        }
        assert!(checked > 300);
    }
}
