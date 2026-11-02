"""Tests for the 2D board solver (Rust `_rust.SolverDictionary`)."""

from pathlib import Path

import pytest

from terminal_scrabble._rust import SolverDictionary

DICT_PATH = str(Path(__file__).resolve().parent.parent / "dictionnary.txt")

# The example board from 2D_SOLVER.md, as a fixed-length string with '|' as
# the line separator ('+' means "no letter"):
#   + + + I +
#   + H A L +
#   + A H + +
#   + + + + +
#   + + + + +
EXAMPLE_GRID = "+++I+|+HAL+|+AH++|+++++|+++++"
SEP = "|"


@pytest.fixture(scope="module")
def solver() -> SolverDictionary:
    """Load the solver dictionary once for all tests in this module."""
    return SolverDictionary(DICT_PATH)


def test_parse_grid(solver: SolverDictionary) -> None:
    rows = solver.parse_grid(EXAMPLE_GRID, SEP)
    assert rows == ["+++I+", "+HAL+", "+AH++", "+++++", "+++++"]


def test_parse_grid_rejects_non_square(solver: SolverDictionary) -> None:
    with pytest.raises(ValueError):
        solver.parse_grid("+++I+|+HAL+", SEP)
    with pytest.raises(ValueError):
        solver.parse_grid("++|+++", SEP)


def test_parse_grid_rejects_invalid_char(solver: SolverDictionary) -> None:
    with pytest.raises(ValueError):
        solver.parse_grid("++A$+|+++++|+++++|+++++|+++++", SEP)


def test_parse_grid_custom_separator(solver: SolverDictionary) -> None:
    rows = solver.parse_grid("++/AB", "/")
    assert rows == ["++", "AB"]


def test_adjacent_positions() -> None:
    # from 2D_SOLVER.md: in '++AB+C++' the adjacent positions are 1, 4 and 6
    assert SolverDictionary.adjacent_positions("++AB+C++") == [1, 4, 6]
    assert SolverDictionary.adjacent_positions("+++++") == []
    assert SolverDictionary.adjacent_positions("+A+++") == [0, 2]


def test_has_substring(solver: SolverDictionary) -> None:
    assert solver.has_substring("HAL")
    assert solver.has_substring("OTO")  # substring of TOTO
    assert not solver.has_substring("QZX")
    assert not solver.has_substring("ZZZZZ")


def test_words_with_prefix(solver: SolverDictionary) -> None:
    words = solver.words_with_prefix("TO")
    assert "TOTO" in words
    assert all(w.startswith("TO") for w in words)
    assert solver.words_with_prefix("ZZZZZ") == []


def test_one_letter_placements(solver: SolverDictionary) -> None:
    p = solver.one_letter_placements(EXAMPLE_GRID, SEP, "LTO", 0)
    assert len(p) == 5 and all(len(row) == 5 for row in p)
    # top right: L or T can follow the I (IL, IT exist)
    assert "L" in p[0][4]
    assert "T" in p[0][4]
    # one step behind: O can follow the L (LO exists)
    assert "O" in p[1][4]
    # bottom left: L can extend the HA column (HAL exists)
    assert "L" in p[3][1]


def test_one_letter_placements_with_joker(solver: SolverDictionary) -> None:
    # with a joker and an empty rack, any letter fitting both directions works
    p = solver.one_letter_placements(EXAMPLE_GRID, SEP, "", 1)
    assert "O" in p[1][4]
    # without jokers and with an empty rack, nothing is placeable
    p0 = solver.one_letter_placements(EXAMPLE_GRID, SEP, "", 0)
    assert all(cell == "" for row in p0 for cell in row)


def test_render_placements(solver: SolverDictionary) -> None:
    rendered = solver.render_placements(EXAMPLE_GRID, SEP, "LTO", 0)
    lines = rendered.splitlines()
    assert len(lines) == 5
    assert "I" in lines[0] and "H" in lines[1]
    # with a rack of only Q, no adjacent cell can take a letter: they show '!'
    rendered_q = solver.render_placements(EXAMPLE_GRID, SEP, "Q", 0)
    assert "!" in rendered_q


def test_find_plays(solver: SolverDictionary) -> None:
    plays = solver.find_plays(EXAMPLE_GRID, SEP, "ILTO", 0)
    assert len(plays) > 0

    def find(word: str, row: int, col: int, horizontal: bool):
        return next(
            p
            for p in plays
            if p.word == word and p.row == row and p.col == col and p.horizontal == horizontal
        )

    # HALO extends HAL horizontally: H+A+L+O = 7
    assert find("HALO", 1, 1, True).score == 7
    # HAI extends the HA column vertically: H+A+I = 6
    assert find("HAI", 1, 1, False).score == 6
    # IL after the I on the top line: I+L = 2
    assert find("IL", 0, 3, True).score == 2
    # IL on the bottom line: I+L = 2 plus the cross word HAL = 6
    il_bottom = find("IL", 3, 0, True)
    assert il_bottom.score == 8
    assert il_bottom.placed == [(3, 0, "I"), (3, 1, "L")]
    # sorted by score, descending
    scores = [p.score for p in plays]
    assert scores == sorted(scores, reverse=True)


def test_find_plays_with_jokers(solver: SolverDictionary) -> None:
    plays = solver.find_plays(EXAMPLE_GRID, SEP, "TO", 2)
    toto = next(
        p for p in plays if p.word == "TOTO" and not p.horizontal and p.row == 0 and p.col == 4
    )
    # the two missing letters are played with jokers
    assert toto.joker_positions == [2, 3]
    # main word T+O = 2 (jokers score 0), cross words IT = 2 and HALO = 7
    assert toto.score == 11


def test_find_plays_empty_board_center_rule(solver: SolverDictionary) -> None:
    grid = SEP.join(["+++++"] * 5)
    plays = solver.find_plays(grid, SEP, "IL", 0)
    assert len(plays) > 0
    for p in plays:
        assert p.word in ("IL", "LI")  # the only words the rack can form
        if p.horizontal:
            assert p.row == 2 and p.col <= 2 < p.col + len(p.word)
        else:
            assert p.col == 2 and p.row <= 2 < p.row + len(p.word)


def test_find_plays_rejects_joker_in_rack(solver: SolverDictionary) -> None:
    with pytest.raises(ValueError):
        solver.find_plays(EXAMPLE_GRID, SEP, "AB*", 0)


def test_find_plays_rejects_invalid_grid(solver: SolverDictionary) -> None:
    with pytest.raises(ValueError):
        solver.find_plays("+++I+|+HAL+", SEP, "ILTO", 0)
