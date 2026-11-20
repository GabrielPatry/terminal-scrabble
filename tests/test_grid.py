"""Tests for the Board grid model."""

from collections import Counter

import pytest

from terminal_scrabble.grid import (
    BOARD_SIZE,
    BONUS_LABELS,
    CELL_COUNT,
    EMPTY,
    Board,
    bonus_at,
)


def test_new_board_is_all_empty() -> None:
    board = Board()
    assert board.to_string() == EMPTY * CELL_COUNT


def test_index_roundtrip() -> None:
    board = Board()
    assert board.index(0, 0) == 0
    assert board.index(7, 7) == 7 * BOARD_SIZE + 7
    assert board.index(14, 14) == CELL_COUNT - 1


def test_index_out_of_bounds() -> None:
    board = Board()
    with pytest.raises(IndexError):
        board.index(-1, 0)
    with pytest.raises(IndexError):
        board.index(0, BOARD_SIZE)
    with pytest.raises(IndexError):
        board.index(BOARD_SIZE, 0)


def test_place_and_get() -> None:
    board = Board()
    board.place(3, 5, "A")
    assert board.get(3, 5) == "A"
    assert board.get(0, 0) == EMPTY


def test_place_rejects_multi_char_tile() -> None:
    board = Board()
    with pytest.raises(ValueError):
        board.place(0, 0, "AB")


def test_init_rejects_wrong_size() -> None:
    with pytest.raises(ValueError):
        Board("+" * (CELL_COUNT - 1))


def test_init_from_string() -> None:
    cells = EMPTY * 10 + "Q" + EMPTY * (CELL_COUNT - 11)
    board = Board(cells)
    assert board.get(0, 10) == "Q"
    assert board.to_string() == cells


def test_str_returns_flat_string() -> None:
    board = Board()
    assert str(board) == EMPTY * CELL_COUNT


def test_equality() -> None:
    a = Board()
    b = Board()
    assert a == b
    a.place(0, 0, "Z")
    assert a != b
    assert a != "not a board"


def test_bonus_at_known_squares() -> None:
    assert bonus_at(0, 0) == "TW"
    assert bonus_at(0, 7) == "TW"
    assert bonus_at(7, 0) == "TW"
    assert bonus_at(14, 14) == "TW"
    assert bonus_at(7, 7) == "DW"
    assert bonus_at(1, 1) == "DW"
    assert bonus_at(0, 3) == "DL"
    assert bonus_at(7, 3) == "DL"
    assert bonus_at(1, 5) == "TL"
    assert bonus_at(5, 5) == "TL"
    assert bonus_at(0, 1) is None
    assert bonus_at(7, 4) is None


def test_bonus_at_symmetric() -> None:
    for r in range(BOARD_SIZE):
        for c in range(BOARD_SIZE):
            assert bonus_at(r, c) == bonus_at(BOARD_SIZE - 1 - r, c)
            assert bonus_at(r, c) == bonus_at(r, BOARD_SIZE - 1 - c)
            assert bonus_at(r, c) == bonus_at(BOARD_SIZE - 1 - r, BOARD_SIZE - 1 - c)


def test_bonus_at_counts() -> None:
    counts = Counter(
        bonus_at(r, c) for r in range(BOARD_SIZE) for c in range(BOARD_SIZE)
    )
    assert counts["TW"] == 8
    assert counts["DW"] == 17
    assert counts["TL"] == 12
    assert counts["DL"] == 24
    assert counts[None] == CELL_COUNT - 61
    assert set(BONUS_LABELS) == {"DL", "TL", "DW", "TW"}


def test_bonus_at_out_of_bounds() -> None:
    assert bonus_at(-1, 0) is None
    assert bonus_at(0, BOARD_SIZE) is None
