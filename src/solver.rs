//! 2D scrabble solver, implementing the steps described in `2D_SOLVER.md`:
//!
//! 1. parse the grid (fixed-length string, lines joined by a separator char),
//! 2. find the adjacent positions of every line (row and column),
//! 3. one-letter placing investigation: for each line and each column, which
//!    letters can be placed on the adjacent cells so that the segment through
//!    the cell is a dictionary word (checked in constant time on the
//!    nested-map dictionary). This yields TWO anchor grids:
//!    - the *horizontal anchors* grid (row check): letters that can appear
//!      in a horizontal segment, constraining the **vertical** words,
//!    - the *vertical anchors* grid (column check): letters that can appear
//!      in a vertical segment, constraining the **horizontal** words,
//! 4. full resolution: each line is resolved by a single grouped walk of
//!    the nested map — one walk per word start consumes the line cell by
//!    cell and finds every fitting word at once (all lengths), each placed
//!    tile being validated by the anchor grid perpendicular to the word
//!    direction,
//! 5. score each retained play and sort by score.
//!
//! Jokers: with `jokers > 0` the one-letter investigation assumes any letter
//! can be placed; once placed, a joker is a fixed letter scoring 0.

use std::collections::HashSet;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::dictionary::{load_and_validate_dictionary, rack_counts, TrieNode, WordIndex};
use crate::get_letter_value;
use crate::ScoredWord;
use crate::grid2d::{adjacent_positions, Grid2D, EMPTY, WILDCARD};

/// A possible play: a dictionary word placed on the board, with its score.
#[pyclass]
#[derive(Debug, Clone)]
pub struct Play {
    /// The dictionary word that is placed.
    #[pyo3(get)]
    pub word: String,
    /// Scrabble score of the play (main word + cross words, jokers score 0).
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

/// The two anchor grids produced by the one-letter investigation:
/// `horizontal` holds the letters validated by the row check (they constrain
/// vertical words), `vertical` the letters validated by the column check
/// (they constrain horizontal words).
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

/// Step 3 of `2D_SOLVER.md`, for one line: mark, for every empty position of
/// `line` *adjacent to a tile*, the candidate letters whose segment through
/// that position is a dictionary word.
fn mark_line(
    line: &[char],
    candidates: &[char],
    index: &WordIndex,
    mut mark: impl FnMut(usize, usize),
) {
    for p in adjacent_positions(line) {
        for &c in candidates {
            if index.matches_pattern(&segment_at(line, p, c)) {
                mark(p, (c as u8 - b'A') as usize);
            }
        }
    }
}

/// Step 3 of `2D_SOLVER.md`: the one-letter placing investigation, producing
/// the two anchor grids of the spec. On an empty board, the center cell of
/// both grids gets every candidate letter (the first word must cover it).
pub fn compute_anchor_grids(
    grid: &Grid2D,
    rack: &[char],
    jokers: usize,
    index: &WordIndex,
) -> AnchorGrids {
    let n = grid.size;
    let candidates = candidate_letters(rack, jokers);
    if !grid.has_letters() {
        let mut out = vec![vec![String::new(); n]; n];
        let (cr, cc) = grid.center();
        out[cr][cc] = candidates.iter().collect();
        return AnchorGrids {
            horizontal: out.clone(),
            vertical: out,
        };
    }
    AnchorGrids {
        horizontal: anchor_grid(grid, &candidates, index, true),
        vertical: anchor_grid(grid, &candidates, index, false),
    }
}

/// The `n x n` grid of the letters placeable on each line (rows when
/// `horizontal`, columns otherwise), as sorted letter strings.
fn anchor_grid(
    grid: &Grid2D,
    candidates: &[char],
    index: &WordIndex,
    horizontal: bool,
) -> Vec<Vec<String>> {
    let n = grid.size;
    let mut ok = vec![[false; 26]; n * n];
    for i in 0..n {
        let line = if horizontal { grid.row(i) } else { grid.col(i) };
        mark_line(&line, candidates, index, |p, li| {
            let (r, c) = if horizontal { (i, p) } else { (p, i) };
            ok[r * n + c][li] = true;
        });
    }
    let letters = |cell: usize| -> String {
        (0..26)
            .filter(|&li| ok[cell][li])
            .map(|li| (b'A' + li as u8) as char)
            .collect()
    };
    (0..n)
        .map(|r| (0..n).map(|c| letters(r * n + c)).collect())
        .collect()
}

/// Per-cell adjacency, per direction: `row[r][c]` is true when a tile sits
/// left or right of `(r, c)`, `col[r][c]` when a tile sits above or below.
fn adjacency_grids(grid: &Grid2D) -> (Vec<Vec<bool>>, Vec<Vec<bool>>) {
    let n = grid.size;
    let mut row = vec![vec![false; n]; n];
    let mut col = vec![vec![false; n]; n];
    for r in 0..n {
        for p in adjacent_positions(&grid.row(r)) {
            row[r][p] = true;
        }
    }
    for c in 0..n {
        for p in adjacent_positions(&grid.col(c)) {
            col[p][c] = true;
        }
    }
    (row, col)
}

/// The cells where the one-letter investigation found a placeable letter in
/// either anchor grid: every play must cover at least one of them (on an
/// empty board, the center cell is the only one).
fn seed_grid(grid: &Grid2D, anchors: &AnchorGrids) -> Vec<Vec<bool>> {
    let n = grid.size;
    (0..n)
        .map(|r| {
            (0..n)
                .map(|c| {
                    !anchors.horizontal[r][c].is_empty() || !anchors.vertical[r][c].is_empty()
                })
                .collect()
        })
        .collect()
}

/// One line (row or column) of the board, resolved by a single grouped walk
/// of the nested-map dictionary: instead of restarting a word search for
/// every position, the walk starts at each valid word start and consumes the
/// line cell by cell, descending only where the dictionary continues. Every
/// word that can be placed there — all lengths at once — falls out of one
/// walk.
struct LineWalk<'a> {
    grid: &'a Grid2D,
    index: &'a WordIndex,
    /// The line being walked.
    line: &'a [char],
    /// Row number when horizontal, column number when vertical.
    line_idx: usize,
    /// True when the line is a row.
    horizontal: bool,
    /// The anchor grid perpendicular to the line: the letters allowed on the
    /// cells next to a tile in that direction.
    cross_anchors: &'a [Vec<String>],
    /// Per-cell adjacency in the perpendicular direction.
    cross_adj: &'a [Vec<bool>],
    /// The cells where a play may connect (see `seed_grid`).
    seeds: &'a [Vec<bool>],
    /// Rack letter counts and remaining jokers.
    rack: [usize; 26],
    jokers: usize,
    /// Walk state: the word built so far, which of its letters were played
    /// as jokers, the tiles it placed and the seeds its window covers.
    word: Vec<char>,
    joker_flags: Vec<bool>,
    placed: Vec<(usize, char)>,
    seeds_seen: usize,
    /// The plays found by the walk.
    plays: Vec<Play>,
}

impl<'a> LineWalk<'a> {
    /// Walk the line from every valid start and collect the plays. A word
    /// cannot begin right after a tile, and a start is only worth walking
    /// when the line still holds a seed ahead: every play must cover one.
    fn collect(&mut self) {
        let n = self.line.len();
        let mut seed_ahead = vec![false; n + 1];
        for i in (0..n).rev() {
            let (r, c) = self.coords(i);
            seed_ahead[i] = self.seeds[r][c] || seed_ahead[i + 1];
        }
        for s in 0..n {
            if (s == 0 || self.line[s - 1] == EMPTY) && seed_ahead[s] {
                self.word.clear();
                self.joker_flags.clear();
                self.placed.clear();
                self.seeds_seen = 0;
                self.walk(self.index.trie().root(), s, s);
            }
        }
    }

    /// The grid coordinates of position `i` on the line.
    fn coords(&self, i: usize) -> (usize, usize) {
        if self.horizontal {
            (self.line_idx, i)
        } else {
            (i, self.line_idx)
        }
    }

    /// Depth-first walk: `node` is the trie node reached by the word built
    /// from cells `s..i` of the line. Record a play whenever the word can
    /// validly end here, then try to consume cell `i`.
    fn walk(&mut self, node: &'a TrieNode, s: usize, i: usize) {
        // the word ends at cell i-1: valid when the next cell is empty (or
        // the line ends), it placed at least one tile, and its window
        // covers a seed
        if self.word.len() >= 2
            && node.is_word()
            && (i == self.line.len() || self.line[i] == EMPTY)
            && !self.placed.is_empty()
            && self.seeds_seen > 0
        {
            self.record(s);
        }
        if i == self.line.len() {
            return;
        }
        let (r, c) = self.coords(i);
        match self.line[i] {
            EMPTY => self.walk_free(node, s, i, r, c),
            // wildcard tile: any letter fits, no tile is placed
            WILDCARD => {
                for li in 0..26 {
                    let letter = (b'A' + li as u8) as char;
                    if let Some(child) = node.child(letter) {
                        self.word.push(letter);
                        self.joker_flags.push(false);
                        self.enter(r, c);
                        self.walk(child, s, i + 1);
                        self.leave(r, c);
                        self.joker_flags.pop();
                        self.word.pop();
                    }
                }
            }
            fixed => {
                if let Some(child) = node.child(fixed) {
                    self.word.push(fixed);
                    self.enter(r, c);
                    self.walk(child, s, i + 1);
                    self.leave(r, c);
                    self.word.pop();
                }
            }
        }
    }

    /// Consume an empty cell: try every letter allowed there — from the rack
    /// when we still hold it, as a joker otherwise — and always within the
    /// letters the perpendicular anchor grid allows next to a tile.
    fn walk_free(&mut self, node: &'a TrieNode, s: usize, i: usize, r: usize, c: usize) {
        let anchored = self.cross_adj[r][c];
        for li in 0..26 {
            let letter = (b'A' + li as u8) as char;
            if anchored && !self.cross_anchors[r][c].contains(letter) {
                continue;
            }
            let Some(child) = node.child(letter) else {
                continue;
            };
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
            self.placed.push((i - s, letter));
            self.enter(r, c);
            self.walk(child, s, i + 1);
            self.leave(r, c);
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

    /// Enter cell `(r, c)`: count it when the window covers a seed there.
    fn enter(&mut self, r: usize, c: usize) {
        self.seeds_seen += self.seeds[r][c] as usize;
    }

    /// Leave cell `(r, c)`, undoing `enter`.
    fn leave(&mut self, r: usize, c: usize) {
        self.seeds_seen -= self.seeds[r][c] as usize;
    }

    /// Record the play for the word built so far, placed at `s`.
    fn record(&mut self, s: usize) {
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
            .map(|&(k, ch)| {
                let i = s + k;
                if self.horizontal {
                    (self.line_idx, i, ch)
                } else {
                    (i, self.line_idx, ch)
                }
            })
            .collect();
        let score = score_play(self.grid, self.horizontal, self.line_idx, s, &self.word, &joker_positions);
        let (row, col) = if self.horizontal {
            (self.line_idx, s)
        } else {
            (s, self.line_idx)
        };
        self.plays.push(Play {
            score,
            row,
            col,
            horizontal: self.horizontal,
            joker_positions,
            placed,
            word,
        });
    }
}

/// Resolve one line of the board with a single grouped walk of the
/// dictionary.
fn collect_line_plays(
    grid: &Grid2D,
    anchors: &AnchorGrids,
    adjacency: &(Vec<Vec<bool>>, Vec<Vec<bool>>),
    seeds: &[Vec<bool>],
    rack: &[char],
    jokers: usize,
    index: &WordIndex,
    horizontal: bool,
    line_idx: usize,
    line: &[char],
) -> Vec<Play> {
    let (row_adj, col_adj) = adjacency;
    let mut walk = LineWalk {
        grid,
        index,
        line,
        line_idx,
        horizontal,
        cross_anchors: if horizontal {
            &anchors.vertical
        } else {
            &anchors.horizontal
        },
        cross_adj: if horizontal { col_adj } else { row_adj },
        seeds,
        rack: rack_counts(rack),
        jokers,
        word: Vec::new(),
        joker_flags: Vec::new(),
        placed: Vec::new(),
        seeds_seen: 0,
        plays: Vec::new(),
    };
    walk.collect();
    walk.plays
}

/// Steps 3-5 of `2D_SOLVER.md`: all playable words on the board with their
/// scores, sorted by score (descending) then by word. Each line is resolved
/// by one grouped walk of the nested-map dictionary per word start, so the
/// dictionary is never scanned word by word.
pub fn solve_board(grid: &Grid2D, rack: &[char], jokers: usize, index: &WordIndex) -> Vec<Play> {
    let anchors = compute_anchor_grids(grid, rack, jokers, index);
    let adjacency = adjacency_grids(grid);
    let seeds = seed_grid(grid, &anchors);
    let mut plays = Vec::new();
    for r in 0..grid.size {
        let line = grid.row(r);
        plays.extend(collect_line_plays(
            grid,
            &anchors,
            &adjacency,
            &seeds,
            rack,
            jokers,
            index,
            true,
            r,
            &line,
        ));
    }
    for c in 0..grid.size {
        let line = grid.col(c);
        plays.extend(collect_line_plays(
            grid,
            &anchors,
            &adjacency,
            &seeds,
            rack,
            jokers,
            index,
            false,
            c,
            &line,
        ));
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
    /// Value of the word cell `k`: the tile already on the board when there
    /// is one (wildcards score 0), else the placed letter (0 as a joker).
    let cell_value = |k: usize| -> u32 {
        let (r, c) = if horizontal {
            (line_idx, start + k)
        } else {
            (start + k, line_idx)
        };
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
    let mut total = (0..word.len()).map(cell_value).sum();
    // cross words through the newly placed tiles
    let (dr, dc) = if horizontal { (1isize, 0isize) } else { (0isize, 1isize) };
    for k in 0..word.len() {
        let (r, c) = if horizontal {
            (line_idx, start + k)
        } else {
            (start + k, line_idx)
        };
        if grid.get(r, c) != EMPTY {
            continue;
        }
        let run = cross_run(grid.size, &grid.cells, r, c, dr, dc);
        if !run.is_empty() {
            total += cell_value(k)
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
        }
    }
    total
}

/// Render one anchor grid in the style of `2D_SOLVER.md`: tiles as letters,
/// placeable cells as their letters (or `(L|T)`), `!` for cells adjacent in
/// the grid's direction where nothing is placeable, `+` elsewhere.
fn render_anchor_grid(
    grid: &Grid2D,
    letters: &[Vec<String>],
    adjacency: &[Vec<bool>],
) -> String {
    let n = grid.size;
    let mut out = String::new();
    for r in 0..n {
        let mut cells = Vec::new();
        for c in 0..n {
            let cell = grid.get(r, c);
            let adjacent = adjacency[r][c];
            let display = if cell != EMPTY {
                cell.to_string()
            } else if adjacent && !letters[r][c].is_empty() {
                format!(
                    "({})",
                    letters[r][c]
                        .chars()
                        .map(|c| c.to_string())
                        .collect::<Vec<_>>()
                        .join("|")
                )
            } else if adjacent {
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
    let (row_adj, col_adj) = adjacency_grids(grid);
    format!(
        "horizontal anchors (to form vertical words)\n{}\n\nvertical anchors (to form horizontal words)\n{}",
        render_anchor_grid(grid, &anchors.horizontal, &row_adj),
        render_anchor_grid(grid, &anchors.vertical, &col_adj),
    )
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
    /// Load a dictionary file and build the nested-map and sorted lookup
    /// structures.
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
    /// nested-map dictionary with the available letters.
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
    /// least one dictionary word starts with. One grouped walk of the
    /// nested map finds them all at once.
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

    /// Does the dictionary contain `word`? (one walk of the nested map)
    pub fn is_word(&self, word: String) -> bool {
        self.index.is_word(&word.to_uppercase())
    }

    /// Does at least one dictionary word start with `prefix`? (one walk of
    /// the nested map — a non-null walk, see 2D_SOLVER.md)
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
        let g = Grid2D::parse(&grid, separator).map_err(|e| PyErr::new::<PyValueError, _>(e))?;
        let rack = parse_rack(&rack).map_err(|e| PyErr::new::<PyValueError, _>(e))?;
        let anchors = compute_anchor_grids(&g, &rack, jokers, &self.index);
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
        let g = Grid2D::parse(&grid, separator).map_err(|e| PyErr::new::<PyValueError, _>(e))?;
        let rack = parse_rack(&rack).map_err(|e| PyErr::new::<PyValueError, _>(e))?;
        let anchors = compute_anchor_grids(&g, &rack, jokers, &self.index);
        Ok(render_anchor_grids(&g, &anchors))
    }

    /// Full resolution: every playable word with its score, best first.
    pub fn find_plays(
        &self,
        grid: String,
        separator: char,
        rack: String,
        jokers: usize,
    ) -> PyResult<Vec<Play>> {
        let g = Grid2D::parse(&grid, separator).map_err(|e| PyErr::new::<PyValueError, _>(e))?;
        let rack = parse_rack(&rack).map_err(|e| PyErr::new::<PyValueError, _>(e))?;
        Ok(solve_board(&g, &rack, jokers, &self.index))
    }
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
    fn test_anchor_grids_match_spec_example() {
        let idx = spec_index();
        let g = spec_grid();
        let a = compute_anchor_grids(&g, &rack("ABCDE"), 0, &idx);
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
        let a = compute_anchor_grids(&g, &rack("LTO"), 0, &idx);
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
        let a0 = compute_anchor_grids(&g, &rack(""), 0, &idx);
        assert!(a0
            .horizontal
            .iter()
            .flatten()
            .chain(a0.vertical.iter().flatten())
            .all(|s| s.is_empty()));
        // with a joker, any letter fitting the segment works, even with an
        // empty rack: HALO exists, so O is placeable at (1, 4)
        let a1 = compute_anchor_grids(&g, &rack(""), 1, &idx);
        assert_eq!(a1.horizontal[1][4], "O");
        assert_eq!(a1.horizontal[0][4], "L");
    }

    #[test]
    fn test_anchor_grids_empty_board_center() {
        let idx = test_index();
        let g = Grid2D::parse("+++++|+++++|+++++|+++++|+++++", '|').unwrap();
        let a = compute_anchor_grids(&g, &rack("IL"), 0, &idx);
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
    fn test_solve_board_spec_example_only_play_is_a_at_02() {
        // the full resolution of the 2D_SOLVER.md example: the only thing to
        // do is placing an 'A' at (0, 2), forming AA horizontally and ABAC
        // vertically (both plays score AA + ABAC = 10)
        let idx = spec_index();
        let g = spec_grid();
        let plays = solve_board(&g, &rack("ABCDE"), 0, &idx);
        assert_eq!(plays.len(), 2, "plays: {plays:?}");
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
    }

    #[test]
    fn test_solve_board_spec_example_bac_blocked_by_cross_word() {
        // BAC on line 0 would need BBAC (or CBAC) to exist vertically:
        // the vertical anchors at (0, 2) only allow A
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

    #[test]
    fn test_cross_run() {
        // 4x4 grid, row-major, with H at (1, 1) and A at (2, 1)
        let cells: Vec<char> = "++++|+H++|+A++|++++".split('|').flat_map(|r| r.chars()).collect();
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
        let a = compute_anchor_grids(&g, &rack("ABCDE"), 0, &idx);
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
