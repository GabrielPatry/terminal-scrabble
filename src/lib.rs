use pyo3::prelude::*;
use std::collections::HashSet;
use std::fs::File;
use std::io::{self, BufRead};
use std::path::Path;

/// Letter values according to Scrabble rules
fn get_letter_value(c: char) -> u32 {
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

/// Represents a word with its score and joker positions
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

/// Dictionary for word matching
#[pyclass]
pub struct Dictionary {
    words: Vec<String>,
}

#[pymethods]
impl Dictionary {
    /// Create a new dictionary from a file path
    #[new]
    pub fn new(dict_path: String) -> PyResult<Self> {
        let words = load_and_validate_dictionary(&dict_path)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))?;

        Ok(Self { words })
    }

    /// Get the list of words (for debugging)
    #[getter]
    pub fn words(&self) -> Vec<String> {
        self.words.clone()
    }

    /// Find all valid words that can be formed from the given letters
    pub fn find_words(&self, letters: String) -> Vec<ScoredWord> {
        let input_letters = letters.to_uppercase();

        // Separate jokers from regular letters
        let joker_count = input_letters.chars().filter(|&c| c == '*').count();
        let mut non_joker_letters: Vec<char> =
            input_letters.chars().filter(|&c| c != '*').collect();
        non_joker_letters.sort_unstable();

        // Use a HashSet to track which words we've already found
        let mut seen_words = HashSet::new();
        let mut results = Vec::new();

        for word in &self.words {
            let word_upper = word.to_uppercase();

            // Quick length check
            if word_upper.len() > input_letters.len() {
                continue;
            }

            if let Some((score, joker_positions)) =
                can_form_word(&word_upper, &non_joker_letters, joker_count)
            {
                // Only add if we haven't seen this word before
                if seen_words.insert(word_upper.clone()) {
                    results.push(ScoredWord::new(word_upper, score, joker_positions));
                }
            }
        }

        // Sort by score descending
        results.sort_unstable_by(|a, b| b.score.cmp(&a.score));
        results
    }
}

/// Check if we can form the word from available non-joker letters and jokers
/// Uses two-pointer technique on sorted letters
/// Returns Some((score, joker_positions)) if the word can be formed
fn can_form_word(
    word: &str,
    non_joker_letters: &[char],
    max_jokers: usize,
) -> Option<(u32, Vec<usize>)> {
    // Create sorted version of the word, but track original positions
    let mut word_chars_with_idx: Vec<(char, usize)> =
        word.chars().enumerate().map(|(i, c)| (c, i)).collect();
    word_chars_with_idx.sort_unstable_by(|a, b| a.0.cmp(&b.0));

    let mut non_joker_idx = 0;
    let mut jokers_used = 0;
    let mut joker_positions = Vec::new();

    // For each letter in the sorted word (with original index)
    for &(word_char, original_idx) in &word_chars_with_idx {
        let mut found = false;

        // Try to find the letter in non-joker letters
        while non_joker_idx < non_joker_letters.len() {
            let avail_char = non_joker_letters[non_joker_idx];

            if avail_char == word_char {
                // Found a match
                found = true;
                non_joker_idx += 1;
                break;
            } else if avail_char < word_char {
                // This available letter is too small, skip it
                non_joker_idx += 1;
            } else {
                // avail_char > word_char, can't match with non-joker
                break;
            }
        }

        if !found {
            // Try to use a joker
            if jokers_used < max_jokers {
                jokers_used += 1;
                joker_positions.push(original_idx);
                found = true;
            }
        }

        if !found {
            return None;
        }
    }

    // Calculate score (jokers contribute 0)
    let mut score = 0u32;
    for (i, c) in word.chars().enumerate() {
        if joker_positions.contains(&i) {
            continue;
        }
        score += get_letter_value(c);
    }

    Some((score, joker_positions))
}

/// Load and validate dictionary from file
fn load_and_validate_dictionary(path: &str) -> io::Result<Vec<String>> {
    let path = Path::new(path);
    let file = File::open(path)?;
    let reader = io::BufReader::new(file);

    let mut words = Vec::new();

    for (line_num, line) in reader.lines().enumerate() {
        let line = line?;

        if line.is_empty() {
            continue;
        }

        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        // Check that all characters are alphabetic
        if !trimmed.chars().all(|c| c.is_ascii_alphabetic()) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "Line {}: '{}' contains non-alphabetic characters",
                    line_num + 1,
                    trimmed
                ),
            ));
        }

        words.push(trimmed.to_uppercase());
    }

    Ok(words)
}

/// Python module
#[pymodule]
pub fn _rust(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<ScoredWord>()?;
    m.add_class::<Dictionary>()?;
    Ok(())
}
