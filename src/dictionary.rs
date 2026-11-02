//! Dictionary loading and the sorted lookup structures used by the 2D solver.
//!
//! The [`WordIndex`] keeps the words in three forms so that the checks needed
//! by the solver are dichotomic (binary search) instead of linear scans:
//! - lexicographically sorted words, for prefix search,
//! - words bucketed by length, for "all words of length L" scans,
//! - a suffix index (all suffixes of all words, sorted), so that
//!   "is this segment a substring of some word" is a binary search.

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

/// Sorted dictionary with binary-search ("dichotomic") lookup structures.
pub struct WordIndex {
    /// All words sorted lexicographically: prefix search via binary search.
    words_lex: Vec<String>,
    /// All words sorted by (length, lexicographic): length buckets.
    words_by_len: Vec<String>,
    /// `len_start[l]` is the start offset of length-`l` words in `words_by_len`.
    len_start: Vec<usize>,
    /// All suffixes of all words concatenated in one buffer.
    suffix_buf: String,
    /// Offsets into `suffix_buf`, sorted so the suffixes are lexicographic.
    suffix_off: Vec<u32>,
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
        let (suffix_buf, suffix_off) = build_suffix_index(&words_lex);
        Self {
            words_lex,
            words_by_len,
            len_start,
            suffix_buf,
            suffix_off,
        }
    }

    /// All words, sorted lexicographically.
    pub fn words(&self) -> &[String] {
        &self.words_lex
    }

    /// Does some dictionary word contain `segment` as a substring?
    pub fn has_substring(&self, segment: &str) -> bool {
        if segment.is_empty() {
            return true;
        }
        let buf = &self.suffix_buf;
        let pos = self
            .suffix_off
            .partition_point(|&off| &buf[off as usize..] < segment);
        pos < self.suffix_off.len() && buf[self.suffix_off[pos] as usize..].starts_with(segment)
    }

    /// Wildcard-aware variant of [`WordIndex::has_substring`]: `'*'` in
    /// `pattern` matches any letter. Falls back to a linear scan of the
    /// suffix index only when the pattern actually contains a wildcard.
    pub fn has_pattern(&self, pattern: &[char]) -> bool {
        if !pattern.contains(&'*') {
            let s: String = pattern.iter().collect();
            return self.has_substring(&s);
        }
        let pat: Vec<u8> = pattern.iter().map(|&c| c as u8).collect();
        self.suffix_off.iter().any(|&off| {
            let suf = &self.suffix_buf[off as usize..];
            suf.len() >= pat.len()
                && suf.as_bytes()
                    .iter()
                    .zip(pat.iter())
                    .all(|(&a, &p)| p == b'*' || a == p)
        })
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

/// Concatenate every suffix of every word and sort the offsets so that the
/// suffixes are in lexicographic order (a compact suffix array). Each suffix
/// is terminated by a `'\0'` sentinel (smaller than any letter) so that a
/// suffix can never match across a word boundary.
fn build_suffix_index(words: &[String]) -> (String, Vec<u32>) {
    let mut buf = String::new();
    let mut off = Vec::new();
    for w in words {
        for i in 0..w.len() {
            off.push(buf.len() as u32);
            buf.push_str(&w[i..]);
            buf.push('\0');
        }
    }
    off.sort_unstable_by(|&a, &b| buf[a as usize..].cmp(&buf[b as usize..]));
    (buf, off)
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
    fn test_has_substring() {
        let idx = test_index();
        assert!(idx.has_substring("HAL"));
        assert!(idx.has_substring("TO"));
        assert!(idx.has_substring("OTO"));
        assert!(idx.has_substring("LIT"));
        assert!(!idx.has_substring("LAH"));
        assert!(!idx.has_substring("XYZ"));
        assert!(idx.has_substring(""));
    }

    #[test]
    fn test_has_pattern_without_wildcard_delegates() {
        let idx = test_index();
        assert!(idx.has_pattern(&['H', 'A', 'L']));
        assert!(!idx.has_pattern(&['L', 'A', 'H']));
    }

    #[test]
    fn test_has_pattern_with_wildcard() {
        let idx = test_index();
        assert!(idx.has_pattern(&['H', '*', 'L']));
        assert!(idx.has_pattern(&['*', 'O', 'T', 'O']));
        assert!(!idx.has_pattern(&['*', 'Z', 'Z']));
        assert!(!idx.has_pattern(&['H', 'A', 'L', 'O', 'X']));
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

    #[test]
    fn test_build_suffix_index_sorted_and_sentinel_separated() {
        let (buf, off) = build_suffix_index(&["AB".to_string(), "B".to_string()]);
        let suffixes: Vec<&str> = off.iter().map(|&o| &buf[o as usize..]).collect();
        // offsets are sorted lexicographically
        let mut sorted = suffixes.clone();
        sorted.sort_unstable();
        assert_eq!(suffixes, sorted);
        // "BB" is not a substring of any word: the sentinel prevents the
        // suffix of "AB" from bleeding into the next word
        let idx = WordIndex::new(vec!["AB".to_string(), "B".to_string()]);
        assert!(idx.has_substring("AB"));
        assert!(idx.has_substring("B"));
        assert!(!idx.has_substring("BB"));
        assert!(!idx.has_substring("BA"));
        // suffixes of the same word must not concatenate either
        let idx2 = WordIndex::new(vec!["HAL".to_string(), "HALO".to_string()]);
        assert!(idx2.has_substring("HALO"));
        assert!(!idx2.has_substring("HALA"));
    }
}
