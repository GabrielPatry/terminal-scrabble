//! Dictionary loading and the lookup structures used by the 2D solver.
//!
//! Following the *Implementation* section of `2D_SOLVER.md`, the words are
//! stored in a nested-map structure (a prefix trie): each node maps a letter
//! to the next node, and a node reached after a full word is marked as one.
//! Checking whether a word exists is then a chain of O(1) letter lookups, and
//! a missing word is detected by indexing a missing child (the `None` of the
//! spec's nested dictionaries). A node with no children plays the role of the
//! "hashmap returning null regardless of the key" suggested in the spec.
//!
//! The [`WordIndex`] additionally keeps the words sorted, so that the checks
//! needed by the full resolution are dichotomic (binary search) instead of
//! linear scans:
//! - lexicographically sorted words, for prefix search,
//! - words bucketed by length, for "all words of length L" scans.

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

/// One level of the nested-map word structure: for each letter, the next
/// level (or `None` when no word continues with that letter).
#[derive(Default)]
struct TrieNode {
    children: [Option<Box<TrieNode>>; 26],
    is_word: bool,
}

/// The dictionary as a nested-map (trie) structure: `full_map['A']['B']...`
/// walks one node per letter, and a word exists when the walk ends on a node
/// marked `is_word`. `'*'` in a lookup pattern matches any letter.
pub struct WordTrie {
    root: TrieNode,
}

impl TrieNode {
    fn child(&self, c: char) -> Option<&TrieNode> {
        match c {
            'A'..='Z' => self.children[(c as u8 - b'A') as usize].as_deref(),
            _ => None,
        }
    }

    fn insert_child(&mut self, c: char) -> &mut TrieNode {
        let i = (c as u8 - b'A') as usize;
        self.children[i].get_or_insert_with(|| Box::default())
    }

    /// Does the sub-trie rooted here match `pattern[i..]`?
    fn matches_from(&self, pattern: &[char], i: usize) -> bool {
        if i == pattern.len() {
            return self.is_word;
        }
        match pattern[i] {
            '*' => self
                .children
                .iter()
                .flatten()
                .any(|child| child.matches_from(pattern, i + 1)),
            c => self.child(c).is_some_and(|n| n.matches_from(pattern, i + 1)),
        }
    }
}

impl WordTrie {
    /// Build the trie from validated (uppercase, alphabetic) words.
    pub fn new(words: &[String]) -> Self {
        let mut root = TrieNode::default();
        for word in words {
            let mut node = &mut root;
            for c in word.chars() {
                node = node.insert_child(c);
            }
            node.is_word = true;
        }
        Self { root }
    }

    /// Does `pattern` match a dictionary word, exactly (`'*'` = any letter)?
    pub fn matches(&self, pattern: &[char]) -> bool {
        self.root.matches_from(pattern, 0)
    }

    /// Does the dictionary contain `word`?
    pub fn contains(&self, word: &str) -> bool {
        self.matches(&word.chars().collect::<Vec<_>>())
    }
}

/// Sorted dictionary with the trie and binary-search ("dichotomic") lookup
/// structures needed by the solver.
pub struct WordIndex {
    /// All words sorted lexicographically: prefix search via binary search.
    words_lex: Vec<String>,
    /// All words sorted by (length, lexicographic): length buckets.
    words_by_len: Vec<String>,
    /// `len_start[l]` is the start offset of length-`l` words in `words_by_len`.
    len_start: Vec<usize>,
    /// The nested-map structure for constant-time word existence checks.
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

    /// Does the dictionary contain `word`? (one trie walk, O(len) lookups)
    pub fn is_word(&self, word: &str) -> bool {
        self.trie.contains(word)
    }

    /// Does `pattern` match a dictionary word exactly, with `'*'` matching
    /// any letter (used for board wildcard tiles)?
    pub fn matches_pattern(&self, pattern: &[char]) -> bool {
        self.trie.matches(pattern)
    }

    /// All dictionary words starting with `prefix` (dichotomic search).
    pub fn words_with_prefix(&self, prefix: &str) -> Vec<String> {
        let start = self.words_lex.partition_point(|w| w.as_str() < prefix);
        let mut end = start;
        while end < self.words_lex.len() && self.words_lex[end].starts_with(prefix) {
            end += 1;
        }
        self.words_lex[start..end].to_vec()
    }

    /// All words of exactly `length` letters.
    pub fn bucket(&self, length: usize) -> &[String] {
        let (lo, hi) = self.len_range(length);
        &self.words_by_len[lo..hi]
    }

    /// Absolute range in `words_by_len` of the words of `length` letters that
    /// start with `prefix` (dichotomic search inside the length bucket).
    pub fn prefix_range_in_bucket(&self, length: usize, prefix: &str) -> (usize, usize) {
        let (lo, hi) = self.len_range(length);
        let bucket = &self.words_by_len[lo..hi];
        let start = lo + bucket.partition_point(|w| w.as_str() < prefix);
        let mut end = start;
        while end < hi && self.words_by_len[end].starts_with(prefix) {
            end += 1;
        }
        (start, end)
    }

    /// Absolute range in `words_by_len` of all words of `length` letters.
    pub fn len_range(&self, length: usize) -> (usize, usize) {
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

    #[test]
    fn test_validate_word_valid() {
        assert_eq!(validate_word("hello", 0).unwrap(), Some("HELLO".to_string()));
    }

    #[test]
    fn test_validate_word_empty() {
        assert_eq!(validate_word("", 0).unwrap(), None);
        assert_eq!(validate_word("   ", 0).unwrap(), None);
    }

    #[test]
    fn test_validate_word_invalid() {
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
    fn test_is_word() {
        let idx = test_index();
        assert!(idx.is_word("HAL"));
        assert!(idx.is_word("TOTO"));
        assert!(idx.is_word("HALO"));
        // prefixes of existing words are not words themselves
        assert!(!idx.is_word("HA"));
        assert!(!idx.is_word("HALOS"));
        assert!(!idx.is_word("LAH"));
        assert!(!idx.is_word("XYZ"));
        assert!(!idx.is_word(""));
    }

    #[test]
    fn test_is_word_spec_dictionary() {
        // 'ABAC' exists: the nested-map walk full_map['A']['B']['A']['C']
        // ends on a word node; 'ABB' dies on a missing child
        let idx = spec_index();
        for w in ["ABAC", "BAC", "BADE", "BEC", "CAB", "ABC", "AA", "AB"] {
            assert!(idx.is_word(w), "{w} should be a word");
        }
        assert!(!idx.is_word("ABA"));
        assert!(!idx.is_word("AC"));
        assert!(!idx.is_word("BC"));
        assert!(!idx.is_word("ABACC"));
    }

    #[test]
    fn test_matches_pattern() {
        let idx = test_index();
        assert!(idx.matches_pattern(&['H', 'A', 'L']));
        assert!(!idx.matches_pattern(&['L', 'A', 'H']));
        // '*' matches any letter (board wildcard tiles)
        assert!(idx.matches_pattern(&['H', '*', 'L']));
        assert!(idx.matches_pattern(&['*', 'O', 'T', 'O']));
        assert!(!idx.matches_pattern(&['*', 'Z', 'Z']));
        assert!(!idx.matches_pattern(&['H', 'A', 'L', 'O', 'X']));
    }

    #[test]
    fn test_words_with_prefix() {
        let idx = test_index();
        assert_eq!(idx.words_with_prefix("TO"), vec!["TO", "TOTO"]);
        assert_eq!(idx.words_with_prefix("HA"), vec!["HAL", "HALO", "HAT"]);
        assert!(idx.words_with_prefix("ZZ").is_empty());
        assert_eq!(idx.words_with_prefix(""), idx.words().to_vec());
    }

    #[test]
    fn test_bucket() {
        let idx = test_index();
        assert_eq!(idx.bucket(2).len(), 7);
        assert!(idx.bucket(2).contains(&"IL".to_string()));
        assert_eq!(idx.bucket(3), vec!["HAL", "HAT", "ILL", "LIT"]);
        assert!(idx.bucket(1).is_empty());
        assert!(idx.bucket(99).is_empty());
    }

    #[test]
    fn test_prefix_range_in_bucket() {
        let idx = test_index();
        let (lo, hi) = idx.prefix_range_in_bucket(4, "TO");
        assert_eq!(&idx.words_by_len[lo..hi], &["TOTO".to_string()]);
        let (lo, hi) = idx.prefix_range_in_bucket(3, "HA");
        assert_eq!(
            &idx.words_by_len[lo..hi],
            &["HAL".to_string(), "HAT".to_string()]
        );
        let (lo, hi) = idx.prefix_range_in_bucket(2, "ZZ");
        assert_eq!(lo, hi);
    }

    #[test]
    fn test_len_range() {
        let idx = test_index();
        let (lo, hi) = idx.len_range(2);
        assert_eq!(hi - lo, 7);
        let (lo, hi) = idx.len_range(4);
        assert_eq!(
            &idx.words_by_len[lo..hi],
            &["HALO".to_string(), "TOTO".to_string()]
        );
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
