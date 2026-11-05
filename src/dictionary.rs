//! Dictionary loading and the lookup structures used by the 2D solver.
//!
//! Following the *Implementation* section of `2D_SOLVER.md`, the words are
//! stored in a nested-map structure (a prefix trie): each node maps a letter
//! to the next node. A non-null entry only means that some word *starts*
//! with the letters walked so far — it is a prefix matcher. To also answer
//! "is this a full word?", the structure includes an end-of-sequence
//! character ([`EOS`]) among the possible letters: `full_map['A']['B']['#']`
//! exists exactly when `AB` is a word.
//!
//! The [`WordIndex`] additionally buckets the words by length, so that the
//! full resolution can scan "all words of length L" for each board range.

use std::collections::HashSet;
use std::fs::File;
use std::io::{self, BufRead};
use std::path::Path;

/// Validate a single dictionary line, returning the uppercase word or None if empty.
pub fn validate_word(line: &str, line_num: usize) -> io::Result<Option<String>> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if !trimmed.chars().all(|c| c.is_ascii_alphabetic()) {
        let msg = format!(
            "Line {}: '{}' contains non-alphabetic characters",
            line_num + 1,
            trimmed
        );
        return Err(io::Error::new(io::ErrorKind::InvalidData, msg));
    }
    Ok(Some(trimmed.to_uppercase()))
}

/// Load and validate dictionary from file, deduplicating words.
pub fn load_and_validate_dictionary(path: &str) -> io::Result<Vec<String>> {
    let file = File::open(Path::new(path))?;
    let reader = io::BufReader::new(file);
    let mut seen = HashSet::new();
    let mut words = Vec::new();

    for (line_num, line) in reader.lines().enumerate() {
        if let Some(word) = validate_word(&line?, line_num)? {
            if seen.insert(word.clone()) {
                words.push(word);
            }
        }
    }

    Ok(words)
}

/// Index of the end-of-sequence entry among the children of a node. The
/// end-of-sequence character itself is any special char that is not a
/// letter (`'#'` in `2D_SOLVER.md`); it is included among the possible
/// letters of the nested map, so that a sequence is a full word exactly
/// when its walk ends on an end-of-sequence entry.
const EOS_IDX: usize = 26;

/// One level of the nested-map structure: for each letter `A`-`Z` (plus the
/// end-of-sequence char), the next level, or `None` when no word continues
/// with that character — the `null` of the nested dictionaries of the spec.
#[derive(Default)]
struct TrieNode {
    children: [Option<Box<TrieNode>>; 27],
}

impl TrieNode {
    /// The next level for letter `c`, if some word continues with it.
    fn child(&self, c: char) -> Option<&TrieNode> {
        match c {
            'A'..='Z' => self.children[(c as u8 - b'A') as usize].as_deref(),
            _ => None,
        }
    }

    /// Does the sub-trie rooted here match `pattern[i..]`, ending on an
    /// end-of-sequence entry? `'*'` matches any letter.
    fn matches_from(&self, pattern: &[char], i: usize) -> bool {
        if i == pattern.len() {
            return self.children[EOS_IDX].is_some();
        }
        match pattern[i] {
            '*' => self.children[..EOS_IDX]
                .iter()
                .flatten()
                .any(|child| child.matches_from(pattern, i + 1)),
            c => self.child(c).is_some_and(|n| n.matches_from(pattern, i + 1)),
        }
    }
}

/// The dictionary as the nested-map structure of `2D_SOLVER.md`:
/// `full_map['A']['B']...` walks one node per letter.
pub struct WordTrie {
    root: TrieNode,
}

impl WordTrie {
    /// Build the trie from validated (uppercase, alphabetic) words.
    pub fn new(words: &[String]) -> Self {
        let mut root = TrieNode::default();
        for word in words {
            let mut node = &mut root;
            for c in word.chars() {
                node = node.children[(c as u8 - b'A') as usize].get_or_insert_with(Box::default);
            }
            // mark the end of the word with the end-of-sequence entry
            node.children[EOS_IDX].get_or_insert_with(Box::default);
        }
        WordTrie { root }
    }

    /// Does at least one word start with `prefix`? (the nested maps are
    /// non-null — this is the prefix matching of the spec)
    pub fn has_prefix(&self, prefix: &str) -> bool {
        let mut node = &self.root;
        for c in prefix.chars() {
            match node.child(c) {
                Some(next) => node = next,
                None => return false,
            }
        }
        true
    }

    /// Is `word` a full dictionary word? (its walk ends on an EOS entry)
    pub fn contains(&self, word: &str) -> bool {
        self.matches(&word.chars().collect::<Vec<_>>())
    }

    /// Does `pattern` match a full dictionary word, `'*'` standing for any
    /// letter (used for the wildcard tiles already on the board)?
    pub fn matches(&self, pattern: &[char]) -> bool {
        self.root.matches_from(pattern, 0)
    }
}

/// The dictionary with the lookup structures needed by the solver.
pub struct WordIndex {
    /// All words sorted lexicographically.
    words_lex: Vec<String>,
    /// All words sorted by (length, lexicographic): length buckets.
    words_by_len: Vec<String>,
    /// `len_start[l]` is the start offset of length-`l` words in `words_by_len`.
    len_start: Vec<usize>,
    /// The nested-map structure for the prefix and word existence checks.
    trie: WordTrie,
}

impl WordIndex {
    /// Build the index from validated (uppercase, alphabetic) words.
    pub fn new(mut words: Vec<String>) -> Self {
        words.sort_unstable();
        words.dedup();
        let words_lex = words.clone();
        let mut words_by_len = words;
        words_by_len.sort_unstable_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
        let len_start = build_len_start(&words_by_len);
        let trie = WordTrie::new(&words_lex);
        Self {
            words_lex,
            words_by_len,
            len_start,
            trie,
        }
    }

    /// All words, sorted lexicographically.
    pub fn words(&self) -> &[String] {
        &self.words_lex
    }

    /// Does at least one word start with `prefix`?
    pub fn has_prefix(&self, prefix: &str) -> bool {
        self.trie.has_prefix(prefix)
    }

    /// Is `word` a full dictionary word?
    pub fn is_word(&self, word: &str) -> bool {
        self.trie.contains(word)
    }

    /// Does `pattern` match a full dictionary word, with `'*'` matching any
    /// letter (used for the wildcard tiles already on the board)?
    pub fn matches_pattern(&self, pattern: &[char]) -> bool {
        self.trie.matches(pattern)
    }

    /// All words of exactly `length` letters.
    pub fn bucket(&self, length: usize) -> &[String] {
        let (lo, hi) = self.len_range(length);
        &self.words_by_len[lo..hi]
    }

    /// Absolute range in `words_by_len` of all words of `length` letters.
    fn len_range(&self, length: usize) -> (usize, usize) {
        if length + 1 >= self.len_start.len() {
            let end = self.words_by_len.len();
            return (end, end);
        }
        (self.len_start[length], self.len_start[length + 1])
    }
}

/// `len_start[l]` = first index in `by_len` of a word of length `l` (or of the
/// next present length when no word has exactly length `l`).
fn build_len_start(by_len: &[String]) -> Vec<usize> {
    let max_len = by_len.iter().map(|w| w.len()).max().unwrap_or(0);
    let mut len_start = vec![usize::MAX; max_len + 2];
    for (i, w) in by_len.iter().enumerate() {
        if len_start[w.len()] == usize::MAX {
            len_start[w.len()] = i;
        }
    }
    len_start[max_len + 1] = by_len.len();
    for l in (0..=max_len).rev() {
        if len_start[l] == usize::MAX {
            len_start[l] = len_start[l + 1];
        }
    }
    len_start
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn test_validate_word() {
        assert_eq!(validate_word("hello", 0).unwrap(), Some("HELLO".to_string()));
        assert_eq!(validate_word("  ", 0).unwrap(), None);
        assert!(validate_word("hello123", 0).is_err());
    }

    #[test]
    fn test_load_dictionary_dedup() {
        let mut path = std::env::temp_dir();
        path.push("test_dict_dedup.txt");
        std::fs::write(&path, "HELLO\nWORLD\nHELLO\n").unwrap();
        let words = load_and_validate_dictionary(path.to_str().unwrap()).unwrap();
        assert_eq!(words, vec!["HELLO", "WORLD"]);
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn test_has_prefix() {
        let idx = spec_index();
        // non-null nested maps only mean the prefix exists
        assert!(idx.has_prefix("")); // the root always exists
        assert!(idx.has_prefix("AB")); // AB, ABAC, ABC
        assert!(idx.has_prefix("ABA")); // ABAC
        assert!(idx.has_prefix("ABAC")); // ABAC itself
        assert!(idx.has_prefix("B"));
        assert!(!idx.has_prefix("ABB")); // no word starts with ABB
        assert!(!idx.has_prefix("ABACC"));
        assert!(!idx.has_prefix("D"));
    }

    #[test]
    fn test_is_word() {
        let idx = spec_index();
        // a word exists when its walk ends on an end-of-sequence entry:
        // full_map['A']['B']['#'] exists, so AB is a word...
        for w in ["ABAC", "BAC", "BADE", "BEC", "CAB", "ABC", "AA", "AB"] {
            assert!(idx.is_word(w), "{w} should be a word");
        }
        // ...but full_map['A']['B']['A'] is non-null while ABA is not a word
        assert!(!idx.is_word("ABA"));
        assert!(!idx.is_word("AC"));
        assert!(!idx.is_word("BC"));
        assert!(!idx.is_word("ABACC"));
        assert!(!idx.is_word(""));
    }

    #[test]
    fn test_matches_pattern() {
        let idx = spec_index();
        assert!(idx.matches_pattern(&['A', 'B', 'A', 'C']));
        assert!(!idx.matches_pattern(&['A', 'B', 'A']));
        // '*' matches any letter (board wildcard tiles)
        assert!(idx.matches_pattern(&['A', '*', 'A', 'C']));
        assert!(idx.matches_pattern(&['*', 'A', 'C']));
        assert!(!idx.matches_pattern(&['*', 'B', 'B']));
        assert!(!idx.matches_pattern(&['A', 'B', 'A', 'C', 'X']));
    }

    #[test]
    fn test_bucket() {
        let idx = spec_index();
        assert_eq!(idx.bucket(2), vec!["AA", "AB"]);
        assert_eq!(idx.bucket(3), vec!["ABC", "BAC", "BEC", "CAB"]);
        assert_eq!(idx.bucket(4), vec!["ABAC", "BADE"]);
        assert!(idx.bucket(1).is_empty());
        assert!(idx.bucket(99).is_empty());
    }

    #[test]
    fn test_build_len_start_skips_missing_lengths() {
        let by_len = vec!["A".to_string(), "CCC".to_string()];
        let ls = build_len_start(&by_len);
        assert_eq!(ls[1], 0);
        assert_eq!(ls[2], 1);
        assert_eq!(ls[3], 1);
        assert_eq!(ls[4], 2);
    }
}
