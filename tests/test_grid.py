"""Tests for the Board grid model."""

import pytest

from terminal_scrabble.grid import BOARD_SIZE, CELL_COUNT, EMPTY, Board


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
