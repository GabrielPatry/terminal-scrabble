//! The 2D board as a fixed-length string.
//!
//! The canonical exchange representation is a single string where each line
//! of the square grid is separated by a caller-chosen separator character,
//! e.g. `"+++I+|+HAL+|+AH++|+++++|+++++"` with separator `'|'`. Inside a
//! line, `'+'` means "no letter" and `'*'` is a wildcard tile already on the
//! board (matches any letter, scores 0).

/// Character marking an empty cell.
pub const EMPTY: char = '+';
/// Character marking a wildcard (joker) tile already on the board.
pub const WILDCARD: char = '*';

/// A square grid stored row-major as single characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grid2D {
    /// Number of rows == number of columns.
    pub size: usize,
    /// Row-major cells: `cells[r * size + c]`.
    pub cells: Vec<char>,
}

impl Grid2D {
    /// Parse a grid string whose lines are joined by `separator`.
    ///
    /// The grid must be square: `n` lines of `n` cells each. Letters are
    /// uppercased; allowed cell characters are `A`-`Z`, `'+'` and `'*'`.
    pub fn parse(grid: &str, separator: char) -> Result<Grid2D, String> {
        let rows: Vec<&str> = grid.split(separator).collect();
        let n = rows.len();
        if n == 0 {
            return Err("grid must contain at least one line".to_string());
        }
        for row in &rows {
            if row.chars().count() != n {
                return Err(format!(
                    "grid must be square: got {} lines but a line of {} cells",
                    n,
                    row.chars().count()
                ));
            }
        }
        let mut cells = Vec::with_capacity(n * n);
        for row in rows {
            for c in row.chars() {
                let u = c.to_ascii_uppercase();
                match u {
                    'A'..='Z' | EMPTY | WILDCARD => cells.push(u),
                    _ => return Err(format!("invalid cell character {c:?}")),
                }
            }
        }
        Ok(Grid2D { size: n, cells })
    }

    /// Cell character at `(r, c)`.
    pub fn get(&self, r: usize, c: usize) -> char {
        self.cells[r * self.size + c]
    }

    /// The `r`-th line (row) as characters.
    pub fn row(&self, r: usize) -> Vec<char> {
        self.cells[r * self.size..(r + 1) * self.size].to_vec()
    }

    /// The `c`-th line (column) as characters.
    pub fn col(&self, c: usize) -> Vec<char> {
        (0..self.size).map(|r| self.get(r, c)).collect()
    }

    /// Is the cell empty (`'+'`)?
    pub fn is_empty(&self, r: usize, c: usize) -> bool {
        self.get(r, c) == EMPTY
    }

    /// Does the cell hold a tile (letter or wildcard)?
    pub fn is_letter(&self, r: usize, c: usize) -> bool {
        !self.is_empty(r, c)
    }

    /// Does the board hold at least one tile?
    pub fn has_letters(&self) -> bool {
        self.cells.iter().any(|&c| c != EMPTY)
    }

    /// Center cell, where the first word of the game must pass.
    pub fn center(&self) -> (usize, usize) {
        (self.size / 2, self.size / 2)
    }

    /// The grid back as a list of row strings.
    pub fn to_rows(&self) -> Vec<String> {
        (0..self.size).map(|r| self.row(r).iter().collect()).collect()
    }
}

/// Empty positions of `line` that are adjacent to at least one tile.
///
/// In `"++AB+C++"` the adjacent positions are 1, 4 and 6 (0-indexed).
pub fn adjacent_positions(line: &[char]) -> Vec<usize> {
    let n = line.len();
    (0..n)
        .filter(|&i| {
            line[i] == EMPTY && ((i > 0 && line[i - 1] != EMPTY) || (i + 1 < n && line[i + 1] != EMPTY))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = "+++I+|+HAL+|+AH++|+++++|+++++";

    #[test]
    fn test_parse_example() {
        let g = Grid2D::parse(EXAMPLE, '|').unwrap();
        assert_eq!(g.size, 5);
        assert_eq!(g.cells.len(), 25);
        assert_eq!(g.get(0, 3), 'I');
        assert_eq!(g.get(1, 1), 'H');
        assert_eq!(g.get(2, 2), 'H');
        assert!(g.is_empty(4, 4));
        assert!(g.is_letter(1, 3));
        assert!(g.has_letters());
        assert_eq!(g.center(), (2, 2));
    }

    #[test]
    fn test_parse_lowercase_is_uppercased() {
        let g = Grid2D::parse("ha|++", '|').unwrap();
        assert_eq!(g.get(0, 0), 'H');
        assert_eq!(g.get(0, 1), 'A');
    }

    #[test]
    fn test_parse_wildcard_cell() {
        let g = Grid2D::parse("+*+|+++|+++", '|').unwrap();
        assert_eq!(g.get(0, 1), WILDCARD);
        assert!(g.is_letter(0, 1));
    }

    #[test]
    fn test_parse_rejects_ragged_lines() {
        assert!(Grid2D::parse("++|+++", '|').is_err());
    }

    #[test]
    fn test_parse_rejects_non_square() {
        assert!(Grid2D::parse("+++|+++", '|').is_err());
    }

    #[test]
    fn test_parse_rejects_invalid_char() {
        assert!(Grid2D::parse("++A$+", '|').is_err());
        assert!(Grid2D::parse("++A B", '|').is_err());
    }

    #[test]
    fn test_parse_custom_separator() {
        let g = Grid2D::parse("++/AB", '/').unwrap();
        assert_eq!(g.size, 2);
        assert_eq!(g.get(1, 0), 'A');
    }

    #[test]
    fn test_row_and_col() {
        let g = Grid2D::parse(EXAMPLE, '|').unwrap();
        assert_eq!(g.row(1), vec!['+', 'H', 'A', 'L', '+']);
        assert_eq!(g.col(3), vec!['I', 'L', '+', '+', '+']);
        assert_eq!(g.col(1), vec!['+', 'H', 'A', '+', '+']);
    }

    #[test]
    fn test_to_rows_roundtrip() {
        let g = Grid2D::parse(EXAMPLE, '|').unwrap();
        assert_eq!(g.to_rows().join("|"), EXAMPLE);
    }

    #[test]
    fn test_has_letters_empty_board() {
        let g = Grid2D::parse("+++++|+++++|+++++|+++++|+++++", '|').unwrap();
        assert!(!g.has_letters());
    }

    #[test]
    fn test_adjacent_positions_spec_example() {
        let line: Vec<char> = "++AB+C++".chars().collect();
        assert_eq!(adjacent_positions(&line), vec![1, 4, 6]);
    }

    #[test]
    fn test_adjacent_positions_no_letters() {
        let line: Vec<char> = "+++++".chars().collect();
        assert!(adjacent_positions(&line).is_empty());
    }

    #[test]
    fn test_adjacent_positions_edges() {
        let line: Vec<char> = "+A+++".chars().collect();
        assert_eq!(adjacent_positions(&line), vec![0, 2]);
        let line: Vec<char> = "A+".chars().collect();
        assert_eq!(adjacent_positions(&line), vec![1]);
    }

    #[test]
    fn test_adjacent_positions_wildcard_counts_as_tile() {
        let line: Vec<char> = "+*+++".chars().collect();
        assert_eq!(adjacent_positions(&line), vec![0, 2]);
    }
}
