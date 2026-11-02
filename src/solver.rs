//! 2D scrabble solver, implementing the steps described in `2D_SOLVER.md`:
//!
//! 1. parse the grid (fixed-length string, lines joined by a separator char),
//! 2. find the adjacent positions of every line (row and column),
//! 3. one-letter placing investigation: which letters can be placed on each
//!    adjacent cell consistently in both its row and its column,
//! 4. full resolution: for each playable position, find the free space and
//!    every dictionary word that fits it given the rack (and jokers),
//! 5. score each retained play and sort by score.
//!
//! Jokers: with `jokers > 0` the one-letter investigation assumes any letter
//! can be placed; once placed, a joker is a fixed letter scoring 0.

use std::collections::{HashSet};

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::dictionary::{load_and_validate_dictionary, WordIndex};
use crate::get_letter_value;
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

/// Parse and validate a rack: letters only (uppercased, sorted, deduplicated).
/// Jokers are a separate parameter, so `'*'` in the rack is rejected.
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
    letters.dedup();
    Ok(letters)
}

/// Candidate letters for the one-letter investigation: the rack letters, or
/// every letter when the player holds at least one joker.
fn candidate_letters(rack: &[char], jokers: usize) -> Vec<char> {
    if jokers > 0 {
        (0..26).map(|i| (b'A' + i) as char).collect()
    } else {
        rack.to_vec()
    }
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

/// Mark, for every empty position of `line`, the candidate letters whose
/// segment through that position is a substring of some dictionary word. For
/// a position not adjacent to any tile the segment is the single letter
/// itself, which is placeable whenever the letter appears in the dictionary.
fn mark_line(
    line: &[char],
    candidates: &[char],
    index: &WordIndex,
    mut mark: impl FnMut(usize, usize),
) {
    for (p, &cell) in line.iter().enumerate() {
        if cell != EMPTY {
            continue;
        }
        for &c in candidates {
            if index.has_pattern(&segment_at(line, p, c)) {
                mark(p, (c as u8 - b'A') as usize);
            }
        }
    }
}

/// Step 3 of `2D_SOLVER.md`: the one-letter placing investigation.
///
/// Returns an `n x n` grid where cell `(r, c)` holds the sorted letters that
/// can be placed there consistently in both its row and its column (empty
/// string when no letter is placeable). On an empty board, the center cell
/// gets every candidate letter (first move must cover the center).
pub fn compute_placements(
    grid: &Grid2D,
    rack: &[char],
    jokers: usize,
    index: &WordIndex,
) -> Vec<Vec<String>> {
    let n = grid.size;
    let candidates = candidate_letters(rack, jokers);
    if !grid.has_letters() {
        // empty board: the first word must cover the center cell
        let mut out = vec![vec![String::new(); n]; n];
        let (cr, cc) = grid.center();
        out[cr][cc] = candidates.iter().collect();
        return out;
    }
    let mut row_ok = vec![[false; 26]; n * n];
    let mut col_ok = vec![[false; 26]; n * n];
    for r in 0..n {
        let line = grid.row(r);
        mark_line(&line, &candidates, index, |p, li| {
            row_ok[r * n + p][li] = true;
        });
    }
    for c in 0..n {
        let line = grid.col(c);
        mark_line(&line, &candidates, index, |p, li| {
            col_ok[p * n + c][li] = true;
        });
    }
    let mut out = vec![vec![String::new(); n]; n];
    for r in 0..n {
        for c in 0..n {
            for li in 0..26 {
                if row_ok[r * n + c][li] && col_ok[r * n + c][li] {
                    out[r][c].push((b'A' + li as u8) as char);
                }
            }
        }
    }
    out
}

/// Cells that were part of the one-letter investigation (adjacent to a tile
/// in their row or their column): only those constrain placed letters.
fn investigated_cells(grid: &Grid2D) -> Vec<Vec<bool>> {
    let n = grid.size;
    let mut inv = vec![vec![false; n]; n];
    for r in 0..n {
        for p in adjacent_positions(&grid.row(r)) {
            inv[r][p] = true;
        }
    }
    for c in 0..n {
        for p in adjacent_positions(&grid.col(c)) {
            inv[p][c] = true;
        }
    }
    inv
}

/// Playable positions of a line: adjacent cells with at least one placeable
/// letter (plus the center cell on an empty board).
fn anchors_for_line(
    grid: &Grid2D,
    placements: &[Vec<String>],
    investigated: &[Vec<bool>],
    horizontal: bool,
    line_idx: usize,
) -> Vec<usize> {
    let n = grid.size;
    let mut anchors = Vec::new();
    for p in 0..n {
        let (r, c) = if horizontal {
            (line_idx, p)
        } else {
            (p, line_idx)
        };
        if investigated[r][c] && !placements[r][c].is_empty() {
            anchors.push(p);
        }
    }
    if !grid.has_letters() {
        let (cr, cc) = grid.center();
        let center_pos = if horizontal {
            (line_idx == cr).then_some(cc)
        } else {
            (line_idx == cc).then_some(cr)
        };
        if let Some(p) = center_pos {
            anchors.push(p);
        }
    }
    anchors
}

/// Valid range starts at or before `p`: the cell before the start must be
/// empty (or the board edge), so the placed word is not silently extended.
fn valid_starts(line: &[char], p: usize) -> Vec<usize> {
    (0..=p)
        .filter(|&s| s == 0 || line[s - 1] == EMPTY)
        .collect()
}

/// Valid range ends at or after `p`: the cell after the end must be empty
/// (or the board edge).
fn valid_ends(line: &[char], p: usize) -> Vec<usize> {
    let n = line.len();
    (p..n)
        .filter(|&e| e == n - 1 || line[e + 1] == EMPTY)
        .collect()
}

/// Leading run of fixed letters (A-Z) at the start of the range; stops at the
/// first empty or wildcard cell. Used as the dichotomic search prefix.
fn fixed_prefix(line: &[char], s: usize, e: usize) -> String {
    let mut prefix = String::new();
    for i in s..=e {
        match line[i] {
            c @ 'A'..='Z' => prefix.push(c),
            _ => break,
        }
    }
    prefix
}

/// Match the free letters of a candidate word against the rack, using jokers
/// for the missing ones. Returns the word indices played as jokers.
fn match_free_letters(
    free: &[(usize, char)],
    rack: &[char],
    jokers: usize,
) -> Option<Vec<usize>> {
    let mut sorted: Vec<(usize, char)> = free.to_vec();
    sorted.sort_unstable_by(|a, b| a.1.cmp(&b.1));
    let mut ri = 0usize;
    let mut jokers_used = 0usize;
    let mut joker_positions = Vec::new();
    for &(wi, ch) in &sorted {
        let mut found = false;
        while ri < rack.len() {
            if rack[ri] == ch {
                found = true;
                ri += 1;
                break;
            }
            if rack[ri] < ch {
                ri += 1;
            } else {
                break;
            }
        }
        if !found {
            if jokers_used < jokers {
                jokers_used += 1;
                joker_positions.push(wi);
                found = true;
            }
        }
        if !found {
            return None;
        }
    }
    joker_positions.sort_unstable();
    Some(joker_positions)
}

/// Check one candidate word against a range of a line; build the `Play` when
/// every fixed cell matches, every placed letter is placeable and the rack
/// (plus jokers) supplies the free letters.
#[allow(clippy::too_many_arguments)]
fn check_word(
    grid: &Grid2D,
    placements: &[Vec<String>],
    investigated: &[Vec<bool>],
    rack: &[char],
    jokers: usize,
    horizontal: bool,
    line_idx: usize,
    line: &[char],
    s: usize,
    word: &str,
) -> Option<Play> {
    let chars: Vec<char> = word.chars().collect();
    let mut free: Vec<(usize, char)> = Vec::new();
    for (k, &wc) in chars.iter().enumerate() {
        let i = s + k;
        let (r, c) = if horizontal {
            (line_idx, i)
        } else {
            (i, line_idx)
        };
        match line[i] {
            EMPTY => {
                if investigated[r][c] && !placements[r][c].contains(wc) {
                    return None;
                }
                free.push((k, wc));
            }
            WILDCARD => {}
            cell => {
                if cell != wc {
                    return None;
                }
            }
        }
    }
    let joker_positions = match_free_letters(&free, rack, jokers)?;
    let placed: Vec<(usize, usize, char)> = free
        .iter()
        .map(|&(k, ch)| {
            let i = s + k;
            if horizontal {
                (line_idx, i, ch)
            } else {
                (i, line_idx, ch)
            }
        })
        .collect();
    let (row, col) = if horizontal {
        (line_idx, s)
    } else {
        (s, line_idx)
    };
    let score = score_play(grid, horizontal, line_idx, s, &chars, &joker_positions);
    Some(Play {
        word: word.to_string(),
        score,
        row,
        col,
        horizontal,
        joker_positions,
        placed,
    })
}

/// Try every dictionary word of the right length for the range `[s, e]` of a
/// line, using a dichotomic prefix search when the range starts with fixed
/// letters.
#[allow(clippy::too_many_arguments)]
fn try_range(
    grid: &Grid2D,
    placements: &[Vec<String>],
    investigated: &[Vec<bool>],
    rack: &[char],
    jokers: usize,
    index: &WordIndex,
    horizontal: bool,
    line_idx: usize,
    line: &[char],
    s: usize,
    e: usize,
    seen: &mut HashSet<(bool, usize, usize, String)>,
    plays: &mut Vec<Play>,
) {
    let len = e - s + 1;
    if len < 2 {
        return;
    }
    let empty_count = (s..=e).filter(|&i| line[i] == EMPTY).count();
    if empty_count == 0 || empty_count > rack.len() + jokers {
        return;
    }
    let bucket = index.bucket(len);
    let prefix = fixed_prefix(line, s, e);
    let (lo, hi) = if prefix.is_empty() {
        (0, bucket.len())
    } else {
        let (a, b) = index.prefix_range_in_bucket(len, &prefix);
        let base = index.len_range(len).0;
        (a - base, b - base)
    };
    for wi in lo..hi {
        if let Some(play) = check_word(
            grid,
            placements,
            investigated,
            rack,
            jokers,
            horizontal,
            line_idx,
            line,
            s,
            &bucket[wi],
        ) {
            if seen.insert((horizontal, line_idx, s, play.word.clone())) {
                plays.push(play);
            }
        }
    }
}

/// Explore every playable position of one line (row or column).
#[allow(clippy::too_many_arguments)]
fn collect_line_plays(
    grid: &Grid2D,
    placements: &[Vec<String>],
    investigated: &[Vec<bool>],
    rack: &[char],
    jokers: usize,
    index: &WordIndex,
    horizontal: bool,
    line_idx: usize,
    line: &[char],
    seen: &mut HashSet<(bool, usize, usize, String)>,
    plays: &mut Vec<Play>,
) {
    for p in anchors_for_line(grid, placements, investigated, horizontal, line_idx) {
        for s in valid_starts(line, p) {
            for e in valid_ends(line, p) {
                try_range(
                    grid,
                    placements,
                    investigated,
                    rack,
                    jokers,
                    index,
                    horizontal,
                    line_idx,
                    line,
                    s,
                    e,
                    seen,
                    plays,
                );
            }
        }
    }
}

/// Steps 3-5 of `2D_SOLVER.md`: all playable words on the board with their
/// scores, sorted by score (descending) then by word.
pub fn solve_board(grid: &Grid2D, rack: &[char], jokers: usize, index: &WordIndex) -> Vec<Play> {
    let placements = compute_placements(grid, rack, jokers, index);
    let investigated = investigated_cells(grid);
    let mut seen: HashSet<(bool, usize, usize, String)> = HashSet::new();
    let mut plays = Vec::new();
    for r in 0..grid.size {
        let line = grid.row(r);
        collect_line_plays(
            grid,
            &placements,
            &investigated,
            rack,
            jokers,
            index,
            true,
            r,
            &line,
            &mut seen,
            &mut plays,
        );
    }
    for c in 0..grid.size {
        let line = grid.col(c);
        collect_line_plays(
            grid,
            &placements,
            &investigated,
            rack,
            jokers,
            index,
            false,
            c,
            &line,
            &mut seen,
            &mut plays,
        );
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
fn score_play(
    grid: &Grid2D,
    horizontal: bool,
    line_idx: usize,
    start: usize,
    word: &[char],
    joker_positions: &[usize],
) -> u32 {
    let n = grid.size;
    let mut cells = grid.cells.clone();
    let mut joker_cells: HashSet<(usize, usize)> = HashSet::new();
    for (k, &ch) in word.iter().enumerate() {
        let (r, c) = if horizontal {
            (line_idx, start + k)
        } else {
            (start + k, line_idx)
        };
        if grid.get(r, c) == EMPTY {
            cells[r * n + c] = ch;
            if joker_positions.contains(&k) {
                joker_cells.insert((r, c));
            }
        }
    }
    let value_at = |r: usize, c: usize| -> u32 {
        if joker_cells.contains(&(r, c)) || grid.get(r, c) == WILDCARD {
            0
        } else {
            get_letter_value(cells[r * n + c])
        }
    };
    let mut total = 0u32;
    for k in 0..word.len() {
        let (r, c) = if horizontal {
            (line_idx, start + k)
        } else {
            (start + k, line_idx)
        };
        total += value_at(r, c);
    }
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
        let run = cross_run(n, &cells, r, c, dr, dc);
        if !run.is_empty() {
            total += value_at(r, c) + run.iter().map(|&(rr, cc)| value_at(rr, cc)).sum::<u32>();
        }
    }
    total
}

/// Render the one-letter investigation result in the style of `2D_SOLVER.md`:
/// tiles as letters, placeable cells as their letters (or `(L|T)`), `!` for
/// adjacent cells where nothing is placeable, `+` elsewhere.
pub fn render_placements_grid(grid: &Grid2D, placements: &[Vec<String>]) -> String {
    let n = grid.size;
    let row_adj: Vec<Vec<usize>> = (0..n).map(|r| adjacent_positions(&grid.row(r))).collect();
    let col_adj: Vec<Vec<usize>> = (0..n).map(|c| adjacent_positions(&grid.col(c))).collect();
    let mut out = String::new();
    for r in 0..n {
        let mut cells = Vec::new();
        for c in 0..n {
            let cell = grid.get(r, c);
            let adjacent = row_adj[r].contains(&c) || col_adj[c].contains(&r);
            let display = if cell != EMPTY {
                cell.to_string()
            } else if adjacent && !placements[r][c].is_empty() {
                let p = &placements[r][c];
                if p.len() == 1 {
                    p.clone()
                } else {
                    format!(
                        "({})",
                        p.chars()
                            .map(|c| c.to_string())
                            .collect::<Vec<_>>()
                            .join("|")
                    )
                }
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

/// Dictionary with the lookup structures needed by the 2D solver.
#[pyclass]
pub struct SolverDictionary {
    index: WordIndex,
}

#[pymethods]
impl SolverDictionary {
    /// Load a dictionary file and build the sorted lookup structures.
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

    /// Does some dictionary word contain `segment` as a substring?
    pub fn has_substring(&self, segment: String) -> bool {
        self.index.has_substring(&segment.to_uppercase())
    }

    /// All dictionary words starting with `prefix` (dichotomic search).
    pub fn words_with_prefix(&self, prefix: String) -> Vec<String> {
        self.index.words_with_prefix(&prefix.to_uppercase())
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

    /// One-letter placing investigation: for each cell, the letters that can
    /// be placed there consistently in both directions.
    pub fn one_letter_placements(
        &self,
        grid: String,
        separator: char,
        rack: String,
        jokers: usize,
    ) -> PyResult<Vec<Vec<String>>> {
        let g = Grid2D::parse(&grid, separator).map_err(|e| PyErr::new::<PyValueError, _>(e))?;
        let rack = parse_rack(&rack).map_err(|e| PyErr::new::<PyValueError, _>(e))?;
        Ok(compute_placements(&g, &rack, jokers, &self.index))
    }

    /// The one-letter investigation rendered as a text grid (see 2D_SOLVER.md).
    pub fn render_placements(
        &self,
        grid: String,
        separator: char,
        rack: String,
        jokers: usize,
    ) -> PyResult<String> {
        let g = Grid2D::parse(&grid, separator).map_err(|e| PyErr::new::<PyValueError, _>(e))?;
        let rack = parse_rack(&rack).map_err(|e| PyErr::new::<PyValueError, _>(e))?;
        let placements = compute_placements(&g, &rack, jokers, &self.index);
        Ok(render_placements_grid(&g, &placements))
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

    fn example_grid() -> Grid2D {
        Grid2D::parse(EXAMPLE, '|').unwrap()
    }

    fn rack(s: &str) -> Vec<char> {
        parse_rack(s).unwrap()
    }

    #[test]
    fn test_parse_rack() {
        assert_eq!(rack("olt"), vec!['L', 'O', 'T']);
        assert!(parse_rack("AB*").is_err());
        assert!(parse_rack("A1").is_err());
        assert!(parse_rack("").unwrap().is_empty());
    }

    #[test]
    fn test_candidate_letters_without_joker() {
        assert_eq!(candidate_letters(&rack("LT"), 0), vec!['L', 'T']);
    }

    #[test]
    fn test_candidate_letters_with_joker_is_alphabet() {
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
    fn test_compute_placements_matches_spec_example() {
        let idx = test_index();
        let g = example_grid();
        let p = compute_placements(&g, &rack("LTO"), 0, &idx);
        // top right: L or T after the I (IL, IT exist; IO does not)
        assert_eq!(p[0][4], "LT");
        // one step behind: O after the L (LO exists)
        assert_eq!(p[1][4], "O");
        // bottom left: L or T below the HA column (HAL and HAT exist)
        assert_eq!(p[3][1], "LT");
        // left of the I: nothing forms a word with I on the right
        assert_eq!(p[0][2], "");
        // below the IL column: L would need ILL in the row direction too
        assert_eq!(p[2][3], "");
    }

    #[test]
    fn test_compute_placements_joker_allows_any_letter() {
        let idx = test_index();
        let g = example_grid();
        // without jokers and with an empty rack, nothing is placeable
        let p0 = compute_placements(&g, &rack(""), 0, &idx);
        assert_eq!(p0[1][4], "");
        // with a joker, any letter fitting both directions is placeable,
        // even with an empty rack: LO exists, so O is placeable at (1, 4)
        let p1 = compute_placements(&g, &rack(""), 1, &idx);
        assert_eq!(p1[1][4], "O");
        assert_eq!(p1[0][4], "LT");
    }

    #[test]
    fn test_compute_placements_empty_board_center() {
        let idx = test_index();
        let g = Grid2D::parse("+++++|+++++|+++++|+++++|+++++", '|').unwrap();
        let p = compute_placements(&g, &rack("IL"), 0, &idx);
        assert_eq!(p[2][2], "IL");
        assert!(p.iter().flatten().filter(|s| !s.is_empty()).count() == 1);
    }

    #[test]
    fn test_valid_starts_and_ends() {
        let line: Vec<char> = "++AB+C++".chars().collect();
        assert_eq!(valid_starts(&line, 4), vec![0, 1, 2]);
        assert_eq!(valid_ends(&line, 4), vec![5, 6, 7]);
        assert_eq!(valid_starts(&line, 1), vec![0, 1]);
        assert_eq!(valid_ends(&line, 6), vec![6, 7]);
    }

    #[test]
    fn test_fixed_prefix() {
        let line: Vec<char> = "++AB+C++".chars().collect();
        assert_eq!(fixed_prefix(&line, 2, 5), "AB");
        assert_eq!(fixed_prefix(&line, 4, 5), "");
        assert_eq!(fixed_prefix(&line, 0, 3), "");
    }

    #[test]
    fn test_match_free_letters() {
        let free = vec![(0, 'A'), (2, 'B')];
        assert_eq!(
            match_free_letters(&free, &rack("AB"), 0),
            Some(Vec::<usize>::new())
        );
        assert_eq!(match_free_letters(&free, &rack("A"), 1), Some(vec![2]));
        assert_eq!(match_free_letters(&free, &rack("A"), 0), None);
        assert_eq!(match_free_letters(&free, &rack(""), 2), Some(vec![0, 2]));
        assert_eq!(match_free_letters(&free, &rack(""), 1), None);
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
    fn test_solve_board_toto_with_jokers() {
        let idx = test_index();
        let g = example_grid();
        let plays = solve_board(&g, &rack("TO"), 2, &idx);
        let toto = plays
            .iter()
            .find(|p| p.word == "TOTO" && !p.horizontal && p.row == 0 && p.col == 4)
            .expect("TOTO should be playable vertically from (0,4)");
        assert_eq!(toto.joker_positions, vec![2, 3]);
        // main word T+O = 2 (the two jokers score 0), cross words IT = 2 and
        // HALO = 7 (the O at (1,4) extends the whole HAL run)
        assert_eq!(toto.score, 11);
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
    fn test_render_placements_grid() {
        let idx = test_index();
        let g = example_grid();
        let p = compute_placements(&g, &rack("LTO"), 0, &idx);
        let rendered = render_placements_grid(&g, &p);
        let lines: Vec<&str> = rendered.lines().collect();
        assert_eq!(lines.len(), 5);
        assert!(lines[0].contains("(L|T)"));
        assert!(lines[1].contains('O'));
        assert!(lines[3].contains('L'));
        assert!(lines[0].contains('!'));
    }
}
