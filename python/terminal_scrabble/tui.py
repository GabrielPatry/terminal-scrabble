"""Minimal, clean Textual TUI for terminal-scrabble."""

from __future__ import annotations

from typing import ClassVar

from textual import on
from textual.app import App, ComposeResult
from textual.binding import Binding, BindingType
from textual.containers import Horizontal, Vertical
from textual.events import Key
from textual.message import Message
from textual.widgets import Footer, Header, Input, Label, ListItem, ListView, Static

from terminal_scrabble.grid import BOARD_SIZE, EMPTY, Board

PLACEHOLDER_SUGGESTIONS = [
    ("OXYGEN", 17, 1, 2, False),
    ("ZEPHYR", 23, 4, 8, True),
    ("QUARTZ", 24, 10, 1, False),
    ("JOKER", 15, 7, 7, True),
    ("BLIMP", 11, 12, 4, False),
    ("MYTH", 12, 2, 11, True),
    ("QWERTY", 22, 14, 13, False),
]


class Cell(Static):
    """A single board cell widget: blank when empty, tile-styled when set."""

    can_focus = False

    class Clicked(Message):
        """Posted when the user clicks a cell."""

        def __init__(self, row: int, col: int) -> None:
            super().__init__()
            self.row = row
            self.col = col

    def __init__(self, row: int, col: int) -> None:
        super().__init__("", classes="cell")
        self.row = row
        self.col = col

    def on_click(self) -> None:
        self.post_message(self.Clicked(self.row, self.col))

    def set_tile(self, tile: str) -> None:
        self.add_class("tile")
        self.update(tile)

    def clear_tile(self) -> None:
        self.remove_class("tile")
        self.update("")


class BoardGrid(Static):
    """The 15x15 board: cursor navigation, tile placement and removal."""

    can_focus = True

    BINDINGS: ClassVar[list[BindingType]] = [
        Binding("up", "cursor_up", "up", show=False),
        Binding("down", "cursor_down", "down", show=False),
        Binding("left", "cursor_left", "left", show=False),
        Binding("right", "cursor_right", "right", show=False),
    ]

    def __init__(self) -> None:
        super().__init__(id="board")
        self.board = Board()
        self.cursor_row = 0
        self.cursor_col = 0
        self.preview_cells: list[Cell] = []
        self.preview_word: str = ""

    def compose(self) -> ComposeResult:
        for row in range(BOARD_SIZE):
            for col in range(BOARD_SIZE):
                yield Cell(row, col)

    def on_mount(self) -> None:
        self.update_cursor(0, 0)

    @on(Cell.Clicked)
    def on_cell_clicked(self, event: Cell.Clicked) -> None:
        self.clear_preview()
        self.update_cursor(event.row, event.col)

    @property
    def cells(self) -> list[Cell]:
        return list(self.query(Cell))

    def cell_at(self, row: int, col: int) -> Cell:
        return self.cells[row * BOARD_SIZE + col]

    def update_cursor(self, row: int, col: int) -> None:
        self.cells[self.cursor_row * BOARD_SIZE + self.cursor_col].remove_class(
            "cursor"
        )
        self.cursor_row, self.cursor_col = row, col
        self.cell_at(row, col).add_class("cursor")

    def move_cursor(self, drow: int, dcol: int) -> None:
        row = min(max(self.cursor_row + drow, 0), BOARD_SIZE - 1)
        col = min(max(self.cursor_col + dcol, 0), BOARD_SIZE - 1)
        self.update_cursor(row, col)

    def place(self, tile: str) -> None:
        if self.is_preview(self.cursor_row, self.cursor_col):
            return
        self.board.place(self.cursor_row, self.cursor_col, tile)
        self.cell_at(self.cursor_row, self.cursor_col).set_tile(tile)

    def remove_tile(self) -> None:
        row, col = self.cursor_row, self.cursor_col
        if self.is_preview(row, col):
            return
        self.board.place(row, col, EMPTY)
        self.cell_at(row, col).clear_tile()

    def advance(self, vertical: bool) -> None:
        self.move_cursor(1, 0) if vertical else self.move_cursor(0, 1)

    def is_preview(self, row: int, col: int) -> bool:
        """Whether the cell is currently covered by the overlay."""
        return self.cell_at(row, col).has_class("preview")

    def show_preview(self, word: str, row: int, col: int, vertical: bool) -> None:
        """Display a word overlay at its position, on top of played letters."""
        self.clear_preview()
        self.preview_word = word
        for i, char in enumerate(word):
            cell_row, cell_col = (row + i, col) if vertical else (row, col + i)
            cell = self.cell_at(cell_row, cell_col)
            cell.add_class("preview")
            cell.update(char)
            self.preview_cells.append(cell)

    def clear_preview(self) -> None:
        self.preview_word = ""
        for cell in self.preview_cells:
            cell.remove_class("preview")
            tile = self.board.get(cell.row, cell.col)
            cell.update("" if tile == EMPTY else tile)
        self.preview_cells = []

    def action_cursor_up(self) -> None:
        self.move_cursor(-1, 0)

    def action_cursor_down(self) -> None:
        self.move_cursor(1, 0)

    def action_cursor_left(self) -> None:
        self.move_cursor(0, -1)

    def action_cursor_right(self) -> None:
        self.move_cursor(0, 1)


class SuggestionItem(ListItem):
    """A suggested word with its score and board position for the overlay."""

    def __init__(
        self, word: str, score: int, row: int, col: int, vertical: bool
    ) -> None:
        super().__init__(Static(f"{word}  {score}", classes="suggestion"))
        self.word = word
        self.row = row
        self.col = col
        self.vertical = vertical


class ScrabbleApp(App):
    """Main application: board and toggleable suggestions panel."""

    TITLE = "terminal-scrabble"
    CSS = """
    Screen { layout: vertical; }
    #body { layout: horizontal; height: 1fr; }
    #board-area {
        width: 1fr;
        height: 1fr;
        align: center middle;
    }
    #board {
        layout: grid;
        grid-size: 15 15;
        grid-gutter: 0;
        width: 105;
        height: 45;
    }
    .cell {
        content-align: center middle;
        text-style: bold;
        border: solid $primary-darken-1;
    }
    .cell.tile { border: round $accent; }
    .cell.cursor { background: $primary; }
    .cell.preview {
        border: round $success;
        color: $success;
    }
    #side {
        width: 30;
        height: 1fr;
        layout: vertical;
        padding: 0 1;
        border-left: tall $boost;
    }
    #side-input { margin-top: 1; }
    #side.hidden { display: none; }
    #side-title { color: $text-muted; }
    #suggestions { height: 1fr; }
    """

    BINDINGS: ClassVar[list[BindingType]] = [
        Binding("ctrl+q", "quit", "Quit"),
        Binding("ctrl+s", "toggle_suggestions", "Suggestions"),
        Binding("tab", "app.focus_next", "Focus next", show=False),
    ]

    def __init__(self) -> None:
        super().__init__()
        self.board_widget = BoardGrid()

    def compose(self) -> ComposeResult:
        yield Header(show_clock=False)
        with Horizontal(id="body"):
            with Vertical(id="board-area"):
                yield self.board_widget
            with Vertical(id="side"):
                yield Label("Suggestions", id="side-title")
                yield ListView(
                    *(
                        SuggestionItem(word, score, row, col, vertical)
                        for word, score, row, col, vertical in PLACEHOLDER_SUGGESTIONS
                    ),
                    id="suggestions",
                )
                yield Input(placeholder="letters: ABC*", id="side-input")
        yield Footer()

    def on_mount(self) -> None:
        self.board_widget.focus()

    def action_toggle_suggestions(self) -> None:
        """Show or hide the suggestions sidebar."""
        self.query_one("#side").toggle_class("hidden")

    def on_key(self, event: Key) -> None:
        if not self.board_widget.has_focus:
            return
        if event.key == "backspace":
            self.board_widget.remove_tile()
            return
        if len(event.key) != 1:
            return
        char = event.key.upper()
        if not char.isalpha() and char != "*":
            return
        vertical = event.key.isupper()
        self.board_widget.place(char)
        self.board_widget.advance(vertical)

    @on(Input.Submitted, "#side-input")
    def on_letters_submitted(self, event: Input.Submitted) -> None:
        """Placeholder handler: dynamic suggestions come with the solver."""
        event.input.value = ""
        self.board_widget.focus()

    @on(Cell.Clicked)
    def on_cell_clicked(self, event: Cell.Clicked) -> None:
        self.board_widget.focus()

    @on(ListView.Highlighted, "#suggestions")
    def on_suggestion_highlighted(self, event: ListView.Highlighted) -> None:
        item = event.item
        if not isinstance(item, SuggestionItem):
            self.board_widget.clear_preview()
            return
        self.board_widget.show_preview(item.word, item.row, item.col, item.vertical)


def main() -> None:
    """Entry point for the TUI."""
    ScrabbleApp().run()


if __name__ == "__main__":
    main()
