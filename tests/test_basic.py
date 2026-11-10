"""Tests for terminal-scrabble, based on test_dictionnary.txt.

Loaded dictionary (deduplicated, uppercased): ABAC, BAC, BADE, BEC, CAB,
ABC, AA, AB.
"""

from pathlib import Path

import pytest

from terminal_scrabble._rust import ScoredWord, SolverDictionary
from terminal_scrabble.cli import format_joker_info

DICT_PATH = str(Path(__file__).resolve().parent.parent / "test_dictionnary.txt")

EXPECTED_WORDS = {"ABAC", "BAC", "BADE", "BEC", "CAB", "ABC", "AA", "AB"}


@pytest.fixture(scope="module")
def dictionary() -> Dictionary:
    """Load the test dictionary once for all tests in this module."""
    return Dictionary(DICT_PATH)


def test_dictionary_loading(dictionary: Dictionary) -> None:
    """Test that dictionary loads, deduplicates and uppercases correctly."""
    assert set(dictionary.words) == EXPECTED_WORDS
    assert len(dictionary.words) == len(EXPECTED_WORDS)
    assert all(word.isalpha() for word in dictionary.words)
    assert all(word == word.upper() for word in dictionary.words)


def test_basic_word_matching(dictionary: SolverDictionary) -> None:
    """Test basic word matching without jokers."""
    results = dictionary.find_words("ABC")
    assert {r.word for r in results} == {"ABC", "BAC", "CAB", "AB"}
    for r in results:
        assert isinstance(r, ScoredWord)
        assert all(pos < len(r.word) for pos in r.joker_positions)
    for i in range(1, len(results)):
        assert results[i - 1].score >= results[i].score


def test_word_not_formable(dictionary: Dictionary) -> None:
    """Test that words needing unavailable letters are not returned."""
    results = dictionary.find_words("Z")
    assert len(results) == 0


def test_joker_matching(dictionary: Dictionary) -> None:
    """Test word matching with jokers."""
    results = dictionary.find_words("ABC*")
    assert {r.word for r in results} == {
        "ABC",
        "BAC",
        "CAB",
        "AB",
        "ABAC",
        "BEC",
        "AA",
    }
    joker_words = [r for r in results if r.joker_positions]
    assert {r.word for r in joker_words} == {"ABAC", "BEC", "AA"}


def test_joker_positions(dictionary: Dictionary) -> None:
    """Test the exact joker positions and scores for joker-formed words."""
    results = dictionary.find_words("ABC*")
    by_word = {r.word: r for r in results}
    assert by_word["ABAC"].joker_positions == [2]
    assert by_word["ABAC"].score == 7
    assert by_word["BEC"].joker_positions == [1]
    assert by_word["BEC"].score == 6
    assert by_word["AA"].joker_positions == [1]
    assert by_word["AA"].score == 1


def test_scoring(dictionary: SolverDictionary) -> None:
    """Test that scoring is correct."""
    results = dictionary.find_words("ABC")
    by_word = {r.word: r for r in results}
    assert by_word["ABC"].score == 7
    assert by_word["BAC"].score == 7
    assert by_word["CAB"].score == 7
    assert by_word["AB"].score == 4
    assert by_word["AB"].joker_positions == []


def test_five_letters(dictionary: Dictionary) -> None:
    """Test matching with more letters available."""
    results = dictionary.find_words("ABCDE")
    assert {r.word for r in results} == {
        "ABC",
        "BAC",
        "CAB",
        "AB",
        "BADE",
        "BEC",
    }
    by_word = {r.word: r for r in results}
    assert by_word["BADE"].score == 7
    assert by_word["BADE"].joker_positions == []


def test_five_letters(dictionary: SolverDictionary) -> None:
    """Test matching with more letters available."""
    results = dictionary.find_words("ABCDE")
    assert {r.word for r in results} == {
        "ABC",
        "BAC",
        "CAB",
        "AB",
        "BADE",
        "BEC",
    }
    by_word = {r.word: r for r in results}
    assert by_word["BADE"].score == 7
    assert by_word["BADE"].joker_positions == []


def test_edge_cases(dictionary: SolverDictionary) -> None:
    """Test edge cases."""
    assert len(dictionary.find_words("")) == 0
    assert len(dictionary.find_words("AA")) == 1
    assert len(dictionary.find_words("*****")) == len(EXPECTED_WORDS)


def test_no_duplicates(dictionary: SolverDictionary) -> None:
    """Test that no duplicate words appear in results."""
    for letters in ("ABC*", "ABCDE", "*****"):
        words = [r.word for r in dictionary.find_words(letters)]
        assert len(words) == len(set(words))


def test_word_is_actual_word(dictionary: SolverDictionary) -> None:
    """Test that returned words are actual dictionary words (no '*' substitution)."""
    results = dictionary.find_words("ABC*")
    for r in results:
        assert r.word.isalpha()
        assert r.word in EXPECTED_WORDS
        assert "*" not in r.word


def test_joker_positions_valid(dictionary: SolverDictionary) -> None:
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
