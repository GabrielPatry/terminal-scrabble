"""Tests for the board validation rules (live while typing, strict on blur).

Based on `test_dictionnary.txt`: ABAC, BAC, BADE, BEC, CAB, ABC, AA, AB.
"""

from pathlib import Path

import pytest

from terminal_scrabble._rust import SolverDictionary
from terminal_scrabble.grid import BOARD_SIZE, CELL_COUNT, EMPTY, Board
from terminal_scrabble.validation import (
    CENTER,
    board_runs,
    live_invalid_cells,
    strict_invalid_cells,
    structural_problems,
    tile_cells,
    unknown_word_runs,
)

DICT_PATH = str(Path(__file__).resolve().parent.parent / "test_dictionnary.txt")


@pytest.fixture(scope="module")
def dictionary() -> SolverDictionary:
    """Load the test dictionary once for all tests in this module."""
    return SolverDictionary(DICT_PATH)


def board_with(placements: dict[tuple[int, int], str]) -> Board:
    """An empty board with the given tiles placed."""
    board = Board()
    for (r, c), tile in placements.items():
        board.place(r, c, tile)
    return board


def test_center_is_the_middle_cell() -> None:
    assert CENTER == BOARD_SIZE // 2 == 7


def test_board_runs_rows_then_columns() -> None:
    board = board_with({(7, 7): "A", (7, 8): "B", (8, 7): "C"})
    runs = board_runs(board)
    assert (([(7, 7), (7, 8)], "AB")) in runs  # row 7
    assert (([(8, 7)], "C")) in runs  # row 8
    assert (([(7, 7), (8, 7)], "AC")) in runs  # column 7
    assert (([(7, 8)], "B")) in runs  # column 8
    assert len(runs) == 4


def test_board_runs_empty_board() -> None:
    assert board_runs(Board()) == []


def test_tile_cells() -> None:
    board = board_with({(0, 0): "A", (14, 14): "*"})
    assert tile_cells(board) == {(0, 0), (14, 14)}
    assert tile_cells(Board()) == set()


def test_live_valid_word_on_center_is_not_invalid(dictionary: SolverDictionary) -> None:
    board = board_with({(7, 7): "A", (7, 8): "B"})
    assert live_invalid_cells(board, dictionary) == set()
    assert strict_invalid_cells(board, dictionary) == set()


def test_live_radical_that_is_not_a_word_is_fine(dictionary: SolverDictionary) -> None:
    # ABA is a radical (ABAC starts with it) but not a word: fine while
    # typing, invalid on the strict check
    board = board_with({(7, 7): "A", (7, 8): "B", (7, 9): "A"})
    assert live_invalid_cells(board, dictionary) == set()
    assert strict_invalid_cells(board, dictionary) == {(7, 7), (7, 8), (7, 9)}


def test_live_non_radical_is_invalid(dictionary: SolverDictionary) -> None:
    board = board_with({(7, 7): "A", (7, 8): "B", (7, 9): "X"})
    assert live_invalid_cells(board, dictionary) == {(7, 7), (7, 8), (7, 9)}
    assert strict_invalid_cells(board, dictionary) == {(7, 7), (7, 8), (7, 9)}


def test_live_single_letter_checked_as_radical(dictionary: SolverDictionary) -> None:
    assert live_invalid_cells(board_with({(7, 7): "A"}), dictionary) == set()
    assert live_invalid_cells(board_with({(7, 7): "Z"}), dictionary) == {(7, 7)}


def test_missing_center_marks_every_tile(dictionary: SolverDictionary) -> None:
    board = board_with({(0, 0): "A", (0, 1): "B"})
    assert live_invalid_cells(board, dictionary) == {(0, 0), (0, 1)}
    assert strict_invalid_cells(board, dictionary) == {(0, 0), (0, 1)}


def test_empty_board_is_valid(dictionary: SolverDictionary) -> None:
    board = Board()
    assert live_invalid_cells(board, dictionary) == set()
    assert strict_invalid_cells(board, dictionary) == set()


def test_flying_word_only_invalid_on_strict(dictionary: SolverDictionary) -> None:
    # AB on the center (valid) and BEC far away: BEC is a word, so the live
    # check passes; on the strict check it is flying (not connected)
    board = board_with(
        {(7, 7): "A", (7, 8): "B", (0, 0): "B", (0, 1): "E", (0, 2): "C"}
    )
    assert live_invalid_cells(board, dictionary) == set()
    assert strict_invalid_cells(board, dictionary) == {(0, 0), (0, 1), (0, 2)}


def test_connected_words_are_not_flying(dictionary: SolverDictionary) -> None:
    # AB on the center row, C below the A: the vertical run AC is not a word
    # but the tiles are connected, so only the word check flags them
    board = board_with({(7, 7): "A", (7, 8): "B", (8, 7): "C"})
    assert strict_invalid_cells(board, dictionary) == {(7, 7), (8, 7)}


def test_joker_tile_matches_any_letter(dictionary: SolverDictionary) -> None:
    # A* matches AA and AB: a word and a radical
    board = board_with({(7, 7): "A", (7, 8): "*"})
    assert live_invalid_cells(board, dictionary) == set()
    assert strict_invalid_cells(board, dictionary) == set()
    # Z* matches nothing
    board = board_with({(7, 7): "Z", (7, 8): "*"})
    assert live_invalid_cells(board, dictionary) == {(7, 7), (7, 8)}


def test_without_dictionary_only_center_and_flying_are_checked() -> None:
    board = board_with({(7, 7): "A", (7, 8): "B", (7, 9): "X"})
    assert live_invalid_cells(board, None) == set()
    assert strict_invalid_cells(board, None) == set()
    off_center = board_with({(0, 0): "A"})
    assert live_invalid_cells(off_center, None) == {(0, 0)}
    assert strict_invalid_cells(off_center, None) == {(0, 0)}


def test_unknown_word_runs(dictionary: SolverDictionary) -> None:
    # ABA is a radical but not a word; AB is a word; single tiles are not words
    board = board_with({(7, 7): "A", (7, 8): "B", (7, 9): "A", (9, 9): "C"})
    assert unknown_word_runs(board, dictionary) == [([(7, 7), (7, 8), (7, 9)], "ABA")]
    assert unknown_word_runs(board_with({(7, 7): "A", (7, 8): "B"}), dictionary) == []
    assert unknown_word_runs(Board(), dictionary) == []


def test_structural_problems_empty_board() -> None:
    assert structural_problems(Board()) == []


def test_structural_problems_no_middle() -> None:
    board = board_with({(0, 0): "A", (0, 1): "B"})
    assert structural_problems(board) == ["no word crosses the middle of the board"]


def test_structural_problems_flying_word() -> None:
    board = board_with(
        {(7, 7): "A", (7, 8): "B", (0, 0): "B", (0, 1): "E", (0, 2): "C"}
    )
    assert structural_problems(board) == [
        'the word "BEC" is not linked to the other words'
    ]


def test_structural_problems_no_middle_alone() -> None:
    # when the middle is empty the middle problem already covers the board:
    # flying words are not reported on top of it
    board = board_with({(0, 0): "B", (0, 1): "E", (0, 2): "C"})
    assert structural_problems(board) == ["no word crosses the middle of the board"]


def test_structural_problems_connected_board_is_clean() -> None:
    board = board_with({(7, 7): "A", (7, 8): "B", (8, 7): "C"})
    assert structural_problems(board) == []


def test_board_with_only_empty_cells_string() -> None:
    assert Board().to_string() == EMPTY * CELL_COUNT
