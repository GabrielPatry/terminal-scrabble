"""Tests for terminal-scrabble."""

from pathlib import Path

import pytest

from terminal_scrabble._rust import Dictionary, ScoredWord
from terminal_scrabble.cli import format_joker_info

DICT_PATH = str(Path(__file__).resolve().parent.parent / "dictionnary.txt")


@pytest.fixture(scope="module")
def dictionary() -> Dictionary:
    """Load the dictionary once for all tests in this module."""
    return Dictionary(DICT_PATH)


def test_dictionary_loading(dictionary: Dictionary) -> None:
    """Test that dictionary loads correctly."""
    assert len(dictionary.words) == 411429
    assert all(word.isalpha() for word in dictionary.words)
    assert all(word == word.upper() for word in dictionary.words)


def test_basic_word_matching(dictionary: Dictionary) -> None:
    """Test basic word matching without jokers."""
    results = dictionary.find_words("ABC")
    assert len(results) > 0
    for r in results:
        assert isinstance(r, ScoredWord)
        assert r.score >= 0
        assert all(pos < len(r.word) for pos in r.joker_positions)
    for i in range(1, len(results)):
        assert results[i - 1].score >= results[i].score


def test_joker_matching(dictionary: Dictionary) -> None:
    """Test word matching with jokers."""
    results = dictionary.find_words("ABC*")
    assert len(results) > 0
    joker_words = [r for r in results if r.joker_positions]
    assert len(joker_words) > 0


def test_scoring(dictionary: Dictionary) -> None:
    """Test that scoring is correct."""
    results = dictionary.find_words("ABC")
    bac_results = [r for r in results if r.word == "BAC"]
    assert len(bac_results) == 1
    assert bac_results[0].score == 7


def test_edge_cases(dictionary: Dictionary) -> None:
    """Test edge cases."""
    assert len(dictionary.find_words("")) == 0
    assert len(dictionary.find_words("AA")) > 0
    assert len(dictionary.find_words("*****")) > 0


def test_no_duplicates(dictionary: Dictionary) -> None:
    """Test that no duplicate words appear in results."""
    results = dictionary.find_words("ABC*")
    words = [r.word for r in results]
    assert len(words) == len(set(words))


def test_no_duplicates_no_jokers(dictionary: Dictionary) -> None:
    """Test that no duplicate words appear without jokers."""
    results = dictionary.find_words("ABCDE")
    words = [r.word for r in results]
    assert len(words) == len(set(words))


def test_word_is_actual_word(dictionary: Dictionary) -> None:
    """Test that returned words are actual dictionary words (no '*' substitution)."""
    results = dictionary.find_words("ABC*")
    for r in results:
        assert r.word.isalpha()
        assert "*" not in r.word


def test_joker_positions_valid(dictionary: Dictionary) -> None:
    """Test that joker positions are within word bounds and unique."""
    results = dictionary.find_words("ABC*")
    for r in results:
        assert len(r.joker_positions) == len(set(r.joker_positions))
        assert all(0 <= pos < len(r.word) for pos in r.joker_positions)


def test_format_joker_info_empty() -> None:
    """Test format_joker_info with no jokers."""
    assert format_joker_info([]) == ""


def test_format_joker_info_with_jokers() -> None:
    """Test format_joker_info with joker positions."""
    assert format_joker_info([0, 3]) == "  (jokers at: 0, 3)"
    assert format_joker_info([2]) == "  (jokers at: 2)"
