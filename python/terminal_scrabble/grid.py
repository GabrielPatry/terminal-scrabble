"""Board model for the 15x15 Scrabble grid."""

BOARD_SIZE = 15
CELL_COUNT = BOARD_SIZE * BOARD_SIZE
EMPTY = "+"
JOKER = "*"

#: Premium squares of the standard Scrabble board, as its top half
#: (rows 0-7); the bottom half mirrors it. Kinds: "DL"/"TL" double/triple
#: letter, "DW"/"TW" double/triple word.
_BONUS_TOP_HALF: dict[tuple[int, int], str] = {
    (0, 0): "TW",
    (0, 3): "DL",
    (0, 7): "TW",
    (0, 11): "DL",
    (0, 14): "TW",
    (1, 1): "DW",
    (1, 5): "TL",
    (1, 9): "TL",
    (1, 13): "DW",
    (2, 2): "DW",
    (2, 6): "DL",
    (2, 8): "DL",
    (2, 12): "DW",
    (3, 0): "DL",
    (3, 3): "DW",
    (3, 7): "DL",
    (3, 11): "DW",
    (3, 14): "DL",
    (4, 4): "DW",
    (4, 10): "DW",
    (5, 1): "TL",
    (5, 5): "TL",
    (5, 9): "TL",
    (5, 13): "TL",
    (6, 2): "DL",
    (6, 6): "DL",
    (6, 8): "DL",
    (6, 12): "DL",
    (7, 0): "TW",
    (7, 3): "DL",
    (7, 7): "DW",
    (7, 11): "DL",
    (7, 14): "TW",
}

#: Short label shown on an empty premium cell.
BONUS_LABELS: dict[str, str] = {"DL": "2L", "TL": "3L", "DW": "2W", "TW": "3W"}


def bonus_at(row: int, col: int) -> str | None:
    """Premium kind at (row, col): "DL"/"TL"/"DW"/"TW", or None."""
    if not 0 <= row < BOARD_SIZE or not 0 <= col < BOARD_SIZE:
        return None
    return _BONUS_TOP_HALF.get((min(row, BOARD_SIZE - 1 - row), col))


class Board:
    """Row-major grid stored as a flat list of single-character cells.

    Display format: ``+`` for empty, ``A``-``Z`` for tiles, ``*`` for jokers.
    The flat string form is the canonical exchange representation; the Rust
    solver will consume a variant of it later.
    """

    def __init__(self, cells: str = EMPTY * CELL_COUNT) -> None:
        if len(cells) != CELL_COUNT:
            raise ValueError(f"grid must have exactly {CELL_COUNT} cells")
        self._cells: list[str] = list(cells)

    def index(self, row: int, col: int) -> int:
        """Flat index of a cell, raising IndexError when out of bounds."""
        if not 0 <= row < BOARD_SIZE or not 0 <= col < BOARD_SIZE:
            raise IndexError(f"cell ({row}, {col}) is out of bounds")
        return row * BOARD_SIZE + col

    def get(self, row: int, col: int) -> str:
        """Return the cell character at (row, col)."""
        return self._cells[self.index(row, col)]

    def place(self, row: int, col: int, tile: str) -> None:
        """Place a single-character tile at (row, col)."""
        if len(tile) != 1:
            raise ValueError(f"tile must be a single character, got {tile!r}")
        self._cells[self.index(row, col)] = tile

    def to_string(self) -> str:
        """Return the 225-character flat string form of the grid."""
        return "".join(self._cells)

    def __str__(self) -> str:
        return self.to_string()

    def __eq__(self, other: object) -> bool:
        if not isinstance(other, Board):
            return NotImplemented
        return self._cells == other._cells
