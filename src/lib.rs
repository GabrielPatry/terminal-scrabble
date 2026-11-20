//! Python extension module: the dictionary and the 2D board solver.
//!
//! Everything dictionary-related lives in `dictionary.rs` (the nested-map
//! structure of `2D_SOLVER.md` and its lookups) and `solver.rs` (the board
//! solver and the `SolverDictionary` Python class). This module only keeps
//! the letter values, the `ScoredWord` result type and the module
//! registration.

mod dictionary;
mod grid2d;
mod premium;
mod solver;

use pyo3::prelude::*;

/// Letter values according to Scrabble rules
pub(crate) fn get_letter_value(c: char) -> u32 {
    match c.to_ascii_uppercase() {
        'A' | 'E' | 'I' | 'O' | 'U' | 'L' | 'N' | 'S' | 'T' | 'R' => 1,
        'D' | 'G' => 2,
        'B' | 'C' | 'M' | 'P' => 3,
        'F' | 'H' | 'V' | 'W' | 'Y' => 4,
        'K' => 5,
        'J' | 'X' => 8,
        'Q' | 'Z' => 10,
        _ => 0,
    }
}

/// A word found by the rack-only search, with its score and joker positions.
#[pyclass]
#[derive(Debug, Clone)]
pub struct ScoredWord {
    #[pyo3(get)]
    pub word: String,
    #[pyo3(get)]
    pub score: u32,
    #[pyo3(get)]
    pub joker_positions: Vec<usize>,
}

#[pymethods]
impl ScoredWord {
    #[new]
    fn new(word: String, score: u32, joker_positions: Vec<usize>) -> Self {
        Self {
            word,
            score,
            joker_positions,
        }
    }

    fn __repr__(&self) -> String {
        format!(
            "ScoredWord(word='{}', score={}, jokers={:?})",
            self.word, self.score, self.joker_positions
        )
    }
}

/// Python module
#[pymodule]
pub fn _rust(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<ScoredWord>()?;
    m.add_class::<solver::SolverDictionary>()?;
    m.add_class::<solver::Play>()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_letter_value() {
        assert_eq!(get_letter_value('A'), 1);
        assert_eq!(get_letter_value('D'), 2);
        assert_eq!(get_letter_value('B'), 3);
        assert_eq!(get_letter_value('F'), 4);
        assert_eq!(get_letter_value('K'), 5);
        assert_eq!(get_letter_value('J'), 8);
        assert_eq!(get_letter_value('Q'), 10);
        assert_eq!(get_letter_value('a'), 1);
        assert_eq!(get_letter_value('*'), 0);
    }
}
