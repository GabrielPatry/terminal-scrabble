"""Board model for the 15x15 Scrabble grid."""

BOARD_SIZE = 15
CELL_COUNT = BOARD_SIZE * BOARD_SIZE
EMPTY = "+"
JOKER = "*"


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
