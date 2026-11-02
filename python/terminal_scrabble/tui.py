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

RACK_SIZE = 7
RACK_EMPTY = "."
PLACEHOLDER_SUGGESTIONS = [
    ("OXYGEN", 17),
    ("ZEPHYR", 23),
    ("QUARTZ", 24),
    ("JOKER", 15),
    ("BLIMP", 11),
    ("MYTH", 12),
    ("QWERTY", 22),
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
        self.board.place(self.cursor_row, self.cursor_col, tile)
        self.cell_at(self.cursor_row, self.cursor_col).set_tile(tile)

    def remove_tile(self) -> None:
        row, col = self.cursor_row, self.cursor_col
        self.board.place(row, col, EMPTY)
        self.cell_at(row, col).clear_tile()

    def advance(self, vertical: bool) -> None:
        self.move_cursor(1, 0) if vertical else self.move_cursor(0, 1)

    def show_preview(self, word: str) -> None:
        self.clear_preview()
        self.preview_word = word
        row = BOARD_SIZE // 2
        start = max(0, (BOARD_SIZE - len(word)) // 2)
        for i, char in enumerate(word):
            cell = self.cell_at(row, start + i)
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
    """A suggested word with its score, carrying the word for preview."""

    def __init__(self, word: str, score: int) -> None:
        super().__init__(Static(f"{word}  {score}", classes="suggestion"))
        self.word = word


class RackWidget(Static):
    """Bottom rack display for the player's current tiles."""

    def on_mount(self) -> None:
        self.refresh_tiles([])

    def refresh_tiles(self, rack: list[str]) -> None:
        tiles = rack + [RACK_EMPTY] * (RACK_SIZE - len(rack))
        self.update("  ".join(tiles))


class ScrabbleApp(App):
    """Main application: board, toggleable suggestions and rack."""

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
    #rack-box {
        height: auto;
        width: 100%;
        padding: 0 2;
    }
    #rack-label { width: auto; color: $text-muted; }
    #rack { width: auto; }
    #rack-input { width: 1fr; }
    #side {
        width: 26;
        height: 1fr;
        layout: vertical;
        padding: 0 1;
        border-left: tall $boost;
    }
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
        self.rack: list[str] = []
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
                        SuggestionItem(word, score)
                        for word, score in PLACEHOLDER_SUGGESTIONS
                    ),
                    id="suggestions",
                )
        with Horizontal(id="rack-box"):
            yield Label("Rack:", id="rack-label")
            yield RackWidget(id="rack")
            yield Input(placeholder="letters: ABC*", id="rack-input")
        yield Footer()

    def on_mount(self) -> None:
        self.board_widget.focus()

    def refresh_rack(self) -> None:
        self.query_one(RackWidget).refresh_tiles(self.rack)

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

    @on(Input.Submitted, "#rack-input")
    def on_letters_submitted(self, event: Input.Submitted) -> None:
        letters = event.value.upper()
        if not all(c.isalpha() or c == "*" for c in letters):
            self.notify("Letters only (A-Z or * for joker)")
            return
        self.rack = list(letters)[:RACK_SIZE]
        self.refresh_rack()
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
        self.board_widget.show_preview(item.word)


def main() -> None:
    """Entry point for the TUI."""
    ScrabbleApp().run()


if __name__ == "__main__":
    main()
