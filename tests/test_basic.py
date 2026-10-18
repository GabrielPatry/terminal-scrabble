"""Tests for terminal-scrabble."""

from pathlib import Path

import pytest

from terminal_scrabble._rust import Dictionary, ScoredWord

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
