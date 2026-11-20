//! Premium (bonus) squares of the standard 15x15 Scrabble board.
//!
//! Only the standard 15x15 board carries premiums; a grid of any other
//! size scores plain letter values. A letter bonus multiplies the single
//! tile placed on it, a word bonus multiplies the whole word covering it,
//! and a bonus only counts for a newly placed tile — never for a tile
//! already on the board.

/// A bonus square: letter bonuses multiply one tile, word bonuses
/// multiply the whole word they are covered by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Premium {
    DoubleLetter,
    TripleLetter,
    DoubleWord,
    TripleWord,
}

/// The premium square at `(r, c)` of an `n x n` board: the standard
/// Scrabble layout when `n == 15`, encoded as its top half (rows 0-7,
/// the bottom half mirrors it), no bonus otherwise.
pub fn premium_at(n: usize, r: usize, c: usize) -> Option<Premium> {
    if n != 15 || r >= n || c >= n {
        return None;
    }
    let r = r.min(n - 1 - r);
    use Premium::*;
    match (r, c) {
        (0, 0) | (0, 7) | (0, 14) | (7, 0) | (7, 14) => Some(TripleWord),
        (0, 3) | (0, 11) | (2, 6) | (2, 8) | (3, 0) | (3, 7) | (3, 14) | (6, 2) | (6, 6)
        | (6, 8) | (6, 12) | (7, 3) | (7, 11) => Some(DoubleLetter),
        (1, 1) | (1, 13) | (2, 2) | (2, 12) | (3, 3) | (3, 11) | (4, 4) | (4, 10) | (7, 7) => {
            Some(DoubleWord)
        }
        (1, 5) | (1, 9) | (5, 1) | (5, 5) | (5, 9) | (5, 13) => Some(TripleLetter),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_standard_layout_squares() {
        assert_eq!(premium_at(15, 0, 0), Some(Premium::TripleWord));
        assert_eq!(premium_at(15, 0, 7), Some(Premium::TripleWord));
        assert_eq!(premium_at(15, 7, 0), Some(Premium::TripleWord));
        assert_eq!(premium_at(15, 14, 14), Some(Premium::TripleWord));
        assert_eq!(premium_at(15, 7, 7), Some(Premium::DoubleWord));
        assert_eq!(premium_at(15, 1, 1), Some(Premium::DoubleWord));
        assert_eq!(premium_at(15, 0, 3), Some(Premium::DoubleLetter));
        assert_eq!(premium_at(15, 7, 3), Some(Premium::DoubleLetter));
        assert_eq!(premium_at(15, 1, 5), Some(Premium::TripleLetter));
        assert_eq!(premium_at(15, 5, 5), Some(Premium::TripleLetter));
        assert_eq!(premium_at(15, 0, 1), None);
        assert_eq!(premium_at(15, 7, 4), None);
        assert_eq!(premium_at(15, 8, 8), Some(Premium::DoubleLetter));
    }

    #[test]
    fn test_standard_layout_counts() {
        let mut counts = [0usize; 4];
        for r in 0..15 {
            for c in 0..15 {
                match premium_at(15, r, c) {
                    Some(Premium::TripleWord) => counts[0] += 1,
                    Some(Premium::DoubleWord) => counts[1] += 1,
                    Some(Premium::TripleLetter) => counts[2] += 1,
                    Some(Premium::DoubleLetter) => counts[3] += 1,
                    None => {}
                }
            }
        }
        assert_eq!(counts, [8, 17, 12, 24]);
    }

    #[test]
    fn test_layout_is_symmetric() {
        for r in 0..15 {
            for c in 0..15 {
                let p = premium_at(15, r, c);
                assert_eq!(p, premium_at(15, 14 - r, c));
                assert_eq!(p, premium_at(15, r, 14 - c));
                assert_eq!(p, premium_at(15, 14 - r, 14 - c));
            }
        }
    }

    #[test]
    fn test_other_sizes_have_no_premiums() {
        assert_eq!(premium_at(5, 2, 2), None);
        assert_eq!(premium_at(5, 0, 0), None);
        assert_eq!(premium_at(14, 0, 0), None);
        assert_eq!(premium_at(16, 0, 0), None);
        assert_eq!(premium_at(15, 15, 0), None);
        assert_eq!(premium_at(15, 0, 15), None);
    }
}
