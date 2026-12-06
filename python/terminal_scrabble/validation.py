"""Validation of the board against the dictionary.

Two levels of checking:

- **live** (while the user types): every maximal run of tiles must be a
  radical — at least one dictionary word starts with it — and a non-empty
  grid must have a letter on the middle cell;
- **strict** (when the board loses focus): every run of at least two tiles
  must be a full dictionary word, the middle cell must hold a letter, and no
  tile may be "flying" (not connected to the rest of the board).

A run that is a valid radical but not a valid word (e.g. `ABA` when only
`ABAC` exists) is fine while typing and turns invalid on the strict check.

On blur, the problems split in two cases: `unknown_word_runs` are words the
player may keep after a one-time warning, while `structural_problems` (no
letter on the middle, flying words) leave no choice but to edit the board.
"""

from __future__ import annotations

from terminal_scrabble._rust import SolverDictionary
from terminal_scrabble.grid import BOARD_SIZE, EMPTY, Board

CENTER = BOARD_SIZE // 2

# A maximal run of tiles: its cells as (row, col) and its string ('*' for
# the joker tiles already on the board).
Run = tuple[list[tuple[int, int]], str]


def _runs_in_line(line: list[tuple[int, int]], chars: list[str]) -> list[Run]:
    """Maximal runs of non-empty cells of one line (a row or a column)."""
    runs: list[Run] = []
    i = 0
    while i < len(chars):
        if chars[i] == EMPTY:
            i += 1
            continue
        start = i
        while i < len(chars) and chars[i] != EMPTY:
            i += 1
        runs.append((line[start:i], "".join(chars[start:i])))
    return runs


def board_runs(board: Board) -> list[Run]:
    """Every maximal run of tiles on the board, rows then columns."""
    runs: list[Run] = []
    for r in range(BOARD_SIZE):
        line = [(r, c) for c in range(BOARD_SIZE)]
        chars = [board.get(r, c) for c in range(BOARD_SIZE)]
        runs.extend(_runs_in_line(line, chars))
    for c in range(BOARD_SIZE):
        line = [(r, c) for r in range(BOARD_SIZE)]
        chars = [board.get(r, c) for r in range(BOARD_SIZE)]
        runs.extend(_runs_in_line(line, chars))
    return runs


def tile_cells(board: Board) -> set[tuple[int, int]]:
    """All the cells holding a tile."""
    return {
        (r, c)
        for r in range(BOARD_SIZE)
        for c in range(BOARD_SIZE)
        if board.get(r, c) != EMPTY
    }


def _is_radical(word: str, dictionary: SolverDictionary | None) -> bool:
    """Does at least one dictionary word start with `word`?"""
    if dictionary is None:
        return True
    return dictionary.has_prefix_matching(word)


def _is_word(word: str, dictionary: SolverDictionary | None) -> bool:
    """Is `word` a full dictionary word ('*' tiles match any letter)?"""
    if dictionary is None:
        return True
    return dictionary.is_word(word)


def _center_missing(board: Board) -> bool:
    """A non-empty grid is invalid when the middle cell holds no letter."""
    return board.get(CENTER, CENTER) == EMPTY and bool(tile_cells(board))


def _flying_cells(board: Board) -> set[tuple[int, int]]:
    """Tiles not connected (4-way) to the middle tile."""
    tiles = tile_cells(board)
    if not tiles or board.get(CENTER, CENTER) == EMPTY:
        return set()
    seen = {(CENTER, CENTER)}
    stack = [(CENTER, CENTER)]
    while stack:
        r, c = stack.pop()
        for dr, dc in ((0, 1), (0, -1), (1, 0), (-1, 0)):
            nxt = (r + dr, c + dc)
            if nxt in tiles and nxt not in seen:
                seen.add(nxt)
                stack.append(nxt)
    return tiles - seen


def _run_is_live_ok(
    cells: list[tuple[int, int]],
    word: str,
    covered: set[tuple[int, int]],
    dictionary: SolverDictionary | None,
) -> bool:
    """A run is fine while typing when it is a radical. A single tile
    covered by a longer perpendicular run is checked through that run."""
    if len(cells) >= 2 or cells[0] not in covered:
        return _is_radical(word, dictionary)
    return True


def live_invalid_cells(
    board: Board, dictionary: SolverDictionary | None
) -> set[tuple[int, int]]:
    """Cells to mark red while typing: runs that are not a radical, plus
    every tile when the middle cell is empty."""
    invalid: set[tuple[int, int]] = set()
    runs = board_runs(board)
    covered = {cell for cells, _ in runs if len(cells) >= 2 for cell in cells}
    for cells, word in runs:
        if not _run_is_live_ok(cells, word, covered, dictionary):
            invalid.update(cells)
    if _center_missing(board):
        invalid.update(tile_cells(board))
    return invalid


def unknown_word_runs(board: Board, dictionary: SolverDictionary | None) -> list[Run]:
    """Runs of at least two tiles that are not full dictionary words."""
    return [
        (cells, word)
        for cells, word in board_runs(board)
        if len(cells) >= 2 and not _is_word(word, dictionary)
    ]


def structural_problems(board: Board) -> list[str]:
    """Hard validity problems, with no "continue anyway" possible: no letter
    on the middle cell, or words not linked to the rest of the board."""
    problems: list[str] = []
    if _center_missing(board):
        problems.append("no word crosses the middle of the board")
    flying = _flying_cells(board)
    for cells, word in board_runs(board):
        if len(cells) >= 2 and any(cell in flying for cell in cells):
            problems.append(f'the word "{word}" is not linked to the other words')
    return problems


def strict_invalid_cells(
    board: Board, dictionary: SolverDictionary | None
) -> set[tuple[int, int]]:
    """Cells to mark red on a confirmed invalid board: runs of at least two
    tiles that are not full words, flying tiles, and every tile when the
    middle cell is empty."""
    invalid: set[tuple[int, int]] = set()
    for cells, _ in unknown_word_runs(board, dictionary):
        invalid.update(cells)
    invalid.update(_flying_cells(board))
    if _center_missing(board):
        invalid.update(tile_cells(board))
    return invalid
