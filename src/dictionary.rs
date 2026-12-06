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
pub(crate) struct TrieNode {
    children: [Option<Box<TrieNode>>; 27],
}

impl TrieNode {
    /// The next level for letter `c`, if some word continues with it.
    pub(crate) fn child(&self, c: char) -> Option<&TrieNode> {
        match c {
            'A'..='Z' => self.children[(c as u8 - b'A') as usize].as_deref(),
            _ => None,
        }
    }

    /// Does a full word end on this node? (its end-of-sequence entry)
    pub(crate) fn is_word(&self) -> bool {
        self.children[EOS_IDX].is_some()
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

    /// Does the sub-trie rooted here match `pattern[i..]` as a prefix —
    /// `'*'` matches any letter, and no end-of-sequence entry is required?
    fn prefix_from(&self, pattern: &[char], i: usize) -> bool {
        if i == pattern.len() {
            return true;
        }
        match pattern[i] {
            '*' => self.children[..EOS_IDX]
                .iter()
                .flatten()
                .any(|child| child.prefix_from(pattern, i + 1)),
            c => self.child(c).is_some_and(|n| n.prefix_from(pattern, i + 1)),
        }
    }
}

/// The dictionary as the nested-map structure of `2D_SOLVER.md`:
/// `full_map['A']['B']...` walks one node per letter.
pub struct WordTrie {
    root: TrieNode,
}

impl WordTrie {
    /// The root of the nested map (the empty prefix).
    pub(crate) fn root(&self) -> &TrieNode {
        &self.root
    }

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

    /// Does at least one word start with `pattern`, `'*'` standing for any
    /// letter (the prefix version of [`WordTrie::matches`])?
    pub fn has_prefix_matching(&self, pattern: &[char]) -> bool {
        self.root.prefix_from(pattern, 0)
    }
}

/// The dictionary with the lookup structures needed by the solver.
pub struct WordIndex {
    /// All words sorted lexicographically.
    words_lex: Vec<String>,
    /// The nested-map structure for the prefix and word existence checks.
    trie: WordTrie,
}

impl WordIndex {
    /// Build the index from validated (uppercase, alphabetic) words.
    pub fn new(mut words: Vec<String>) -> Self {
        words.sort_unstable();
        words.dedup();
        let trie = WordTrie::new(&words);
        Self { words_lex: words, trie }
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

    /// Does at least one word start with `pattern`, with `'*'` matching any
    /// letter?
    pub fn has_prefix_matching(&self, pattern: &[char]) -> bool {
        self.trie.has_prefix_matching(pattern)
    }

    /// The nested-map structure itself, for the grouped walks of the solver.
    pub(crate) fn trie(&self) -> &WordTrie {
        &self.trie
    }

    /// All the radicals that can be built from the multiset `letters`, using
    /// at most `jokers` wildcards: every non-empty sequence the player can
    /// assemble that at least one dictionary word starts with. One walk of
    /// the nested map finds them all at once — the grouped version of
    /// trying every letter combination at every board position.
    pub fn find_radicals(&self, letters: &[char], jokers: usize) -> Vec<String> {
        let mut counts = rack_counts(letters);
        let mut radical = Vec::new();
        let mut out = Vec::new();
        radicals_from(&self.trie.root, &mut counts, jokers, &mut radical, &mut out);
        out
    }

    /// All the words having `radical` as their fixed letters: `radical` is a
    /// board window — letters `A`-`Z` must appear at their index, `'+'`
    /// cells are free slots filled from `letters` (with `jokers` wildcards
    /// for the missing ones), `'*'` cells are wildcard tiles matching any
    /// letter. Each word is found once, with as few jokers as possible.
    pub fn find_words_matching(
        &self,
        radical: &[char],
        letters: &[char],
        jokers: usize,
    ) -> Vec<(String, Vec<usize>)> {
        let mut counts = rack_counts(letters);
        let mut word = Vec::new();
        let mut out = Vec::new();
        match_from(
            &self.trie.root,
            radical,
            0,
            &mut counts,
            jokers,
            &mut word,
            &mut out,
        );
        out
    }

    /// All the dictionary words that can be built from the multiset
    /// `letters`, using at most `jokers` wildcards for the missing letters.
    /// Returns each word with the indices played as jokers (empty when
    /// none). The search is a depth-first walk of the nested-map structure:
    /// at each level we descend with every letter still available in the
    /// rack — or with a joker when the rack has none left — so each word
    /// uses as few jokers as possible and is found exactly once.
    pub fn find_words(&self, letters: &[char], jokers: usize) -> Vec<(String, Vec<usize>)> {
        let mut counts = rack_counts(letters);
        let mut out = Vec::new();
        find_from(&self.trie.root, &mut counts, jokers, &mut Vec::new(), &mut out);
        out
    }

}

/// Depth-first search over the trie from `node`: record the word ending
/// here (if any), then descend with every usable letter. `word` accumulates
/// the walked letters with a flag telling whether each one was played as a
/// joker.
fn find_from(
    node: &TrieNode,
    counts: &mut [usize; 26],
    jokers: usize,
    word: &mut Vec<(char, bool)>,
    out: &mut Vec<(String, Vec<usize>)>,
) {
    if node.children[EOS_IDX].is_some() {
        let text: String = word.iter().map(|&(c, _)| c).collect();
        let joker_positions: Vec<usize> = word
            .iter()
            .enumerate()
            .filter(|&(_, &(_, j))| j)
            .map(|(i, _)| i)
            .collect();
        out.push((text, joker_positions));
    }
    for li in 0..26 {
        let Some(child) = node.children[li].as_deref() else {
            continue;
        };
        let c = (b'A' + li as u8) as char;
        if counts[li] > 0 {
            counts[li] -= 1;
            word.push((c, false));
            find_from(child, counts, jokers, word, out);
            word.pop();
            counts[li] += 1;
        } else if jokers > 0 {
            word.push((c, true));
            find_from(child, counts, jokers - 1, word, out);
            word.pop();
        }
    }
}

/// Letter counts of a rack: `counts[i]` holds how many times the letter
/// `A + i` is available. Non-letters are ignored.
pub(crate) fn rack_counts(letters: &[char]) -> [usize; 26] {
    let mut counts = [0usize; 26];
    for &c in letters {
        if c.is_ascii_uppercase() {
            counts[(c as u8 - b'A') as usize] += 1;
        }
    }
    counts
}

/// Depth-first search building every radical: descend with every letter
/// still available in the rack — or with a joker when the rack has none
/// left — recording every node reached (each one is a radical).
fn radicals_from(
    node: &TrieNode,
    counts: &mut [usize; 26],
    jokers: usize,
    radical: &mut Vec<char>,
    out: &mut Vec<String>,
) {
    for li in 0..26 {
        let Some(child) = node.children[li].as_deref() else {
            continue;
        };
        let c = (b'A' + li as u8) as char;
        let as_joker = counts[li] == 0;
        if as_joker {
            if jokers == 0 {
                continue;
            }
        } else {
            counts[li] -= 1;
        }
        radical.push(c);
        out.push(radical.iter().collect());
        radicals_from(child, counts, if as_joker { jokers - 1 } else { jokers }, radical, out);
        radical.pop();
        if as_joker {
            // nothing to restore: the joker was never taken from the rack
        } else {
            counts[li] += 1;
        }
    }
}

/// Depth-first search matching `radical[i..]`: fixed letters and wildcard
/// tiles consume the corresponding trie level, `'+'` cells are filled from
/// the rack (or with a joker), and the radical must end on a full word.
fn match_from(
    node: &TrieNode,
    radical: &[char],
    i: usize,
    counts: &mut [usize; 26],
    jokers: usize,
    word: &mut Vec<(char, bool)>,
    out: &mut Vec<(String, Vec<usize>)>,
) {
    if i == radical.len() {
        if node.children[EOS_IDX].is_some() {
            let text: String = word.iter().map(|&(c, _)| c).collect();
            let joker_positions: Vec<usize> = word
                .iter()
                .enumerate()
                .filter(|&(_, &(_, j))| j)
                .map(|(k, _)| k)
                .collect();
            out.push((text, joker_positions));
        }
        return;
    }
    match radical[i] {
        '+' => {
            for li in 0..26 {
                let Some(child) = node.children[li].as_deref() else {
                    continue;
                };
                let c = (b'A' + li as u8) as char;
                let as_joker = counts[li] == 0;
                if as_joker {
                    if jokers == 0 {
                        continue;
                    }
                } else {
                    counts[li] -= 1;
                }
                word.push((c, as_joker));
                match_from(
                    child,
                    radical,
                    i + 1,
                    counts,
                    if as_joker { jokers - 1 } else { jokers },
                    word,
                    out,
                );
                word.pop();
                if !as_joker {
                    counts[li] += 1;
                }
            }
        }
        // wildcard tile on the board ('*'): any letter, none spent
        '*' => {
            for li in 0..26 {
                let Some(child) = node.children[li].as_deref() else {
                    continue;
                };
                let c = (b'A' + li as u8) as char;
                word.push((c, false));
                match_from(child, radical, i + 1, counts, jokers, word, out);
                word.pop();
            }
        }
        fixed => {
            if let Some(child) = node.child(fixed) {
                word.push((fixed, false));
                match_from(child, radical, i + 1, counts, jokers, word, out);
                word.pop();
            }
        }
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
    use std::collections::HashMap;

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
    fn test_has_prefix_matching() {
        let idx = spec_index();
        // without wildcards it is the plain prefix check
        assert!(idx.has_prefix_matching(&['A', 'B']));
        assert!(idx.has_prefix_matching(&['A', 'B', 'A']));
        assert!(!idx.has_prefix_matching(&['A', 'B', 'B']));
        assert!(!idx.has_prefix_matching(&['D']));
        // '*' matches any letter: AB? has ABAC and ABC, ?AC has ABC
        assert!(idx.has_prefix_matching(&['A', 'B', '*']));
        assert!(idx.has_prefix_matching(&['*', 'A', 'C']));
        assert!(idx.has_prefix_matching(&['*']));
        assert!(!idx.has_prefix_matching(&['*', 'B', 'B']));
        assert!(!idx.has_prefix_matching(&['A', '*', 'X']));
        // the empty pattern is a prefix of everything
        assert!(idx.has_prefix_matching(&[]));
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
    fn test_find_words_respects_letter_counts() {
        let idx = spec_index();
        let found = idx.find_words(&['A', 'B', 'C'], 0);
        let words: HashSet<&str> = found.iter().map(|(w, _)| w.as_str()).collect();
        assert_eq!(words, HashSet::from(["ABC", "BAC", "CAB", "AB"]));
        // ABAC needs two A's and the rack only has one; AA needs two
        assert!(!words.contains("ABAC"));
        assert!(!words.contains("AA"));
        assert!(found.iter().all(|(_, j)| j.is_empty()));
    }

    #[test]
    fn test_find_words_jokers_fill_the_missing_letters() {
        let idx = spec_index();
        let found = idx.find_words(&['A', 'B', 'C'], 1);
        let by_word: HashMap<&str, &[usize]> =
            found.iter().map(|(w, j)| (w.as_str(), j.as_slice())).collect();
        // one joker completes ABAC (second A), BEC (E) and AA (second A);
        // all the rack-only words are still found, without jokers
        assert_eq!(by_word["ABAC"], &[2]);
        assert_eq!(by_word["BEC"], &[1]);
        assert_eq!(by_word["AA"], &[1]);
        assert_eq!(by_word["AB"], &[] as &[usize]);
        assert_eq!(by_word["ABC"], &[] as &[usize]);
        assert_eq!(found.len(), 7);
    }

    #[test]
    fn test_find_words_jokers_only() {
        let idx = spec_index();
        // enough jokers build the whole dictionary, each word found once
        let found = idx.find_words(&[], 5);
        let words: HashSet<&str> = found.iter().map(|(w, _)| w.as_str()).collect();
        assert_eq!(words.len(), 8);
        assert_eq!(found.len(), 8);
        // with an empty rack, every letter of BADE is played as a joker
        let bade = found.iter().find(|(w, _)| w == "BADE").unwrap();
        assert_eq!(bade.1, vec![0, 1, 2, 3]);
    }

    #[test]
    fn test_find_words_nothing_formable() {
        let idx = spec_index();
        assert!(idx.find_words(&[], 0).is_empty());
        assert!(idx.find_words(&['Z'], 0).is_empty());
        assert!(idx.find_words(&['Z'], 1).is_empty());
    }

    #[test]
    fn test_find_radicals() {
        let idx = spec_index();
        // with one A and one B, the only radicals are A, B, AB and BA
        let radicals: HashSet<String> = idx.find_radicals(&['A', 'B'], 0).into_iter().collect();
        assert_eq!(radicals, HashSet::from(["A", "B", "AB", "BA"].map(String::from)));
        // a joker adds the radicals needing exactly one missing letter
        let with_joker: HashSet<String> =
            idx.find_radicals(&['A', 'B'], 1).into_iter().collect();
        for r in ["AA", "ABA", "BE", "CAB"] {
            assert!(with_joker.contains(r), "{r} should be a radical with one joker");
        }
        // ABAC (A and C missing) and BEC (E and C missing) need two jokers
        assert!(!with_joker.contains("ABAC"));
        assert!(!with_joker.contains("BEC"));
    }

    #[test]
    fn test_find_words_matching() {
        let idx = spec_index();
        // '+A+' filled with B and C: BAC and CAB
        let found = idx.find_words_matching(&['+', 'A', '+'], &['B', 'C'], 0);
        let words: Vec<&str> = found.iter().map(|(w, _)| w.as_str()).collect();
        assert_eq!(words, vec!["BAC", "CAB"]);
        assert!(found.iter().all(|(_, j)| j.is_empty()));
        // 'AB+C' with an A in the rack: ABAC, the free slot from the rack
        let found = idx.find_words_matching(&['A', 'B', '+', 'C'], &['A'], 0);
        assert_eq!(found, vec![("ABAC".to_string(), vec![])]);
        // jokers fill the free slots
        let found = idx.find_words_matching(&['A', '+', '+'], &[], 2);
        assert_eq!(found, vec![("ABC".to_string(), vec![1, 2])]);
        // a board wildcard ('*') matches any letter without spending the rack
        let found = idx.find_words_matching(&['A', '*', 'C'], &[], 0);
        assert_eq!(found, vec![("ABC".to_string(), vec![])]);
        // fixed letters must match: no word fits 'AB+A'
        assert!(idx.find_words_matching(&['A', 'B', '+', 'A'], &['A'], 0).is_empty());
    }

}
