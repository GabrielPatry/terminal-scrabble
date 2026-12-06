"""Tests for the 2D board solver (Rust `_rust.SolverDictionary`).

Based on `test_dictionnary.txt`, the dictionary used as example in
`2D_SOLVER.md`: ABAC, BAC, BADE, BEC, CAB, ABC, AA, AB.
"""

from pathlib import Path

import pytest

from terminal_scrabble._rust import SolverDictionary

DICT_PATH = str(Path(__file__).resolve().parent.parent / "test_dictionnary.txt")

# The example board of 2D_SOLVER.md, as a fixed-length string with '|' as
# the line separator ('+' means "no letter"):
#   + + + A +
#   + A B A C
#   + A A + +
#   + + C + +
#   + + + + +
EXAMPLE_GRID = "+++A+|+ABAC|+AA++|++C++|+++++"
SEP = "|"


@pytest.fixture(scope="module")
def solver() -> SolverDictionary:
    """Load the solver dictionary once for all tests in this module."""
    return SolverDictionary(DICT_PATH)


def test_parse_grid(solver: SolverDictionary) -> None:
    rows = solver.parse_grid(EXAMPLE_GRID, SEP)
    assert rows == ["+++A+", "+ABAC", "+AA++", "++C++", "+++++"]


def test_parse_grid_rejects_non_square(solver: SolverDictionary) -> None:
    with pytest.raises(ValueError):
        solver.parse_grid("+++A+|+ABAC", SEP)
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


def test_is_word(solver: SolverDictionary) -> None:
    # a word exists when its walk of the nested map ends on the
    # end-of-sequence entry: full_map['A']['B']['#'] exists
    for word in ("ABAC", "BAC", "BADE", "BEC", "CAB", "ABC", "AA", "AB"):
        assert solver.is_word(word)
    # prefixes of real words are not words themselves
    assert not solver.is_word("ABA")
    assert not solver.is_word("AC")
    assert not solver.is_word("BC")
    assert not solver.is_word("ABACC")
    assert not solver.is_word("")


def test_has_prefix(solver: SolverDictionary) -> None:
    # a non-null walk only means the prefix exists (ABAC, ABC start with AB)
    assert solver.has_prefix("AB")
    assert solver.has_prefix("ABA")  # ABAC starts with ABA
    assert solver.has_prefix("ABAC")
    assert solver.has_prefix("")
    assert not solver.has_prefix("ABB")
    assert not solver.has_prefix("ABACC")
    assert not solver.has_prefix("D")


def test_has_prefix_matching(solver: SolverDictionary) -> None:
    # same as has_prefix without wildcards
    assert solver.has_prefix_matching("AB")
    assert solver.has_prefix_matching("ABA")
    assert not solver.has_prefix_matching("ABB")
    # '*' matches any letter (the joker tiles of the board)
    assert solver.has_prefix_matching("AB*")  # ABAC, ABC
    assert solver.has_prefix_matching("*AC")  # ABC
    assert solver.has_prefix_matching("*")
    assert not solver.has_prefix_matching("*BB")
    assert not solver.has_prefix_matching("A*X")
    # lowercase is uppercased
    assert solver.has_prefix_matching("ab*")


def test_is_word_with_wildcard(solver: SolverDictionary) -> None:
    # '*' matches any letter: A*C matches ABC
    assert solver.is_word("A*C")
    assert solver.is_word("*B")
    assert solver.is_word("AB*")  # ABC
    assert not solver.is_word("A*X")
    assert not solver.is_word("ABX")


def test_find_radicals(solver: SolverDictionary) -> None:
    # with one A and one B, the only radicals are A, B, AB and BA
    assert set(solver.find_radicals("AB", 0)) == {"A", "B", "AB", "BA"}
    # a joker adds the radicals needing exactly one missing letter
    with_joker = set(solver.find_radicals("AB", 1))
    assert {"AA", "ABA", "BE", "CAB"} <= with_joker
    assert "ABAC" not in with_joker  # needs two more letters (A and C)


def test_find_words_matching(solver: SolverDictionary) -> None:
    # '+A+' filled with B and C: BAC and CAB
    found = solver.find_words_matching("+A+", "BC", 0)
    assert {r.word for r in found} == {"BAC", "CAB"}
    assert all(r.joker_positions == [] for r in found)
    # 'AB+C' with an A in the rack: ABAC, the free slot from the rack
    found = solver.find_words_matching("AB+C", "A", 0)
    assert [(r.word, r.score, r.joker_positions) for r in found] == [("ABAC", 8, [])]
    # jokers fill the free slots
    found = solver.find_words_matching("A++", "", 2)
    assert [(r.word, r.joker_positions) for r in found] == [("ABC", [1, 2])]
    # a board wildcard ('*') matches any letter without spending the rack
    found = solver.find_words_matching("A*C", "", 0)
    assert [(r.word, r.score) for r in found] == [("ABC", 7)]
    # fixed letters must match: no word fits 'AB+A'
    assert solver.find_words_matching("AB+A", "A", 0) == []


def test_find_words_matching_rejects_invalid_radical(solver: SolverDictionary) -> None:
    with pytest.raises(ValueError):
        solver.find_words_matching("AB?C", "A", 0)


def test_one_letter_placements(solver: SolverDictionary) -> None:
    horizontal, vertical = solver.one_letter_placements(EXAMPLE_GRID, SEP, "ABCDE", 0)
    assert len(horizontal) == 5 and all(len(row) == 5 for row in horizontal)
    assert len(vertical) == 5 and all(len(row) == 5 for row in vertical)
    # horizontal anchors (row check), as in 2D_SOLVER.md:
    # + +  (A) A (A|B)
    # ! A   B  A C
    # ! A   A  ! +
    # + !   C  ! +
    # + +   +  + +
    assert horizontal[0][2] == "A"  # AA before the A
    assert horizontal[0][4] == "AB"  # AA or AB after the A
    assert horizontal[1][0] == ""  # ?ABAC is not a word
    assert horizontal[2][3] == ""  # AA? is not a word
    assert horizontal[3][1] == ""  # ?C is not a word
    # vertical anchors (column check), as in 2D_SOLVER.md
    assert vertical[0][2] == "A"  # ABAC on top of the BAC column
    assert vertical[0][1] == ""  # ?AA is not a word
    assert vertical[0][4] == ""  # ?C is not a word
    assert vertical[4][2] == ""  # BAC? is not a word
    # cells not adjacent in the grid's direction are not anchors
    assert horizontal[2][4] == ""
    assert vertical[3][3] == ""


def test_one_letter_placements_with_joker(solver: SolverDictionary) -> None:
    # with a joker, any letter fitting the segments is placeable, even with
    # an empty rack
    horizontal, vertical = solver.one_letter_placements(EXAMPLE_GRID, SEP, "", 1)
    assert horizontal[0][2] == "A"
    assert horizontal[0][4] == "AB"
    assert vertical[0][2] == "A"
    # without jokers and with an empty rack, nothing is placeable
    h0, v0 = solver.one_letter_placements(EXAMPLE_GRID, SEP, "", 0)
    assert all(cell == "" for row in h0 for cell in row)
    assert all(cell == "" for row in v0 for cell in row)


def test_render_placements(solver: SolverDictionary) -> None:
    rendered = solver.render_placements(EXAMPLE_GRID, SEP, "ABCDE", 0)
    h, v = rendered.split("\n\n")
    assert h.splitlines()[0] == "horizontal anchors (to form vertical words)"
    assert v.splitlines()[0] == "vertical anchors (to form horizontal words)"
    h_lines = h.splitlines()[1:]
    v_lines = v.splitlines()[1:]
    assert h_lines[0] == "+ + (A) A (A|B)"
    assert h_lines[1] == "! A B A C"
    assert h_lines[2] == "! A A ! +"
    assert h_lines[3] == "+ ! C ! +"
    assert v_lines[0] == "+ ! (A) A !"
    assert v_lines[2] == "+ A A ! !"
    assert v_lines[4] == "+ + ! + +"


def test_find_plays(solver: SolverDictionary) -> None:
    # full resolution of the 2D_SOLVER.md example: placing an 'A' at (0, 2)
    # forms AA horizontally and ABAC vertically, and the anchor at (3, 3) —
    # adjacent to the C of the fourth line — completes CAB twice (plays the
    # previous line-scan approach missed: they connect through an
    # incorporated tile, not through a one-letter anchor)
    plays = solver.find_plays(EXAMPLE_GRID, SEP, "ABCDE", 0)
    assert [(p.word, p.row, p.col, p.horizontal, p.score) for p in plays] == [
        ("AA", 0, 2, True, 10),
        ("ABAC", 0, 2, False, 10),
        ("CAB", 3, 2, True, 7),
        ("CAB", 1, 4, False, 7),
    ]
    assert plays[0].placed == [(0, 2, "A")]
    assert plays[1].placed == [(0, 2, "A")]
    assert plays[2].placed == [(3, 3, "A"), (3, 4, "B")]
    assert plays[3].placed == [(2, 4, "A"), (3, 4, "B")]
    # BAC on line 0 is blocked: BBAC would have to exist vertically
    assert all(p.word != "BAC" for p in plays)


def test_find_plays_with_jokers(solver: SolverDictionary) -> None:
    # same single move with a joker from an empty rack: the joker scores 0
    plays = solver.find_plays(EXAMPLE_GRID, SEP, "", 1)
    assert [(p.word, p.score, p.joker_positions) for p in plays] == [
        ("AA", 8, [0]),
        ("ABAC", 8, [0]),
    ]


def test_find_plays_empty_board_center_rule(solver: SolverDictionary) -> None:
    grid = SEP.join(["+++++"] * 5)
    plays = solver.find_plays(grid, SEP, "AB", 0)
    # the only words the rack can form, all covering the center cell (2, 2)
    assert {p.word for p in plays} == {"AB"}
    for p in plays:
        if p.horizontal:
            assert p.row == 2 and p.col <= 2 < p.col + len(p.word)
        else:
            assert p.col == 2 and p.row <= 2 < p.row + len(p.word)


def test_find_plays_rejects_joker_in_rack(solver: SolverDictionary) -> None:
    with pytest.raises(ValueError):
        solver.find_plays(EXAMPLE_GRID, SEP, "AB*", 0)


def test_find_plays_rejects_invalid_grid(solver: SolverDictionary) -> None:
    with pytest.raises(ValueError):
        solver.find_plays("+++A+|+ABAC", SEP, "ABCDE", 0)
