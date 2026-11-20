"""Minimal, clean Textual TUI for terminal-scrabble."""

from __future__ import annotations

import os
from typing import ClassVar

from textual import on
from textual.app import App, ComposeResult
from textual.binding import Binding, BindingType
from textual.containers import Horizontal, Vertical
from textual.events import Blur, Key
from textual.message import Message
from textual.widgets import Footer, Header, Input, Label, ListItem, ListView, Static

from terminal_scrabble._rust import Play, SolverDictionary
from terminal_scrabble.cli import get_dict_path
from terminal_scrabble.grid import (
    BOARD_SIZE,
    BONUS_LABELS,
    EMPTY,
    JOKER,
    Board,
    bonus_at,
)

SEP = "|"
MAX_SUGGESTIONS = 50


def board_grid_string(board: Board) -> str:
    """Board as the row-per-line string consumed by the Rust solver."""
    flat = board.to_string()
    rows = [flat[r * BOARD_SIZE : (r + 1) * BOARD_SIZE] for r in range(BOARD_SIZE)]
    return SEP.join(rows)


def parse_rack(text: str) -> tuple[str, int]:
    """Split a rack into its letters and its number of jokers."""
    jokers = text.count(JOKER)
    letters = "".join(c for c in text.upper() if c.isalpha())
    return letters, jokers


def load_dictionary(path: str) -> SolverDictionary | None:
    """Load the solver dictionary, returning None when unavailable."""
    if not os.path.exists(path):
        return None
    try:
        return SolverDictionary(path)
    except ValueError:
        return None


class Cell(Static):
    """A single board cell: bonus label when empty, tile-styled when set."""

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
        self.bonus: str | None = bonus_at(row, col)
        if self.bonus is not None:
            self.add_class(f"bonus-{self.bonus.lower()}")
        self.show_empty()

    def on_click(self) -> None:
        self.post_message(self.Clicked(self.row, self.col))

    def empty_content(self) -> str:
        """The bonus label of an empty premium cell, else blank."""
        if self.bonus is None:
            return ""
        return BONUS_LABELS[self.bonus]

    def show_empty(self) -> None:
        """Show the cell as empty: its bonus label if it is a premium one."""
        self.update(self.empty_content())

    def set_tile(self, tile: str) -> None:
        self.add_class("tile")
        self.update(tile)

    def clear_tile(self) -> None:
        self.remove_class("tile")
        self.show_empty()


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
        self.vertical = False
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

    def backspace(self) -> None:
        """Step back against the current direction and remove that tile."""
        self.move_cursor(-1, 0) if self.vertical else self.move_cursor(0, -1)
        self.remove_tile()

    def remove_tile(self) -> None:
        row, col = self.cursor_row, self.cursor_col
        if self.is_preview(row, col):
            return
        self.board.place(row, col, EMPTY)
        self.cell_at(row, col).clear_tile()

    def advance(self) -> None:
        """Move one cell along the current direction."""
        self.move_cursor(1, 0) if self.vertical else self.move_cursor(0, 1)

    def is_preview(self, row: int, col: int) -> bool:
        """Whether the cell is currently covered by the overlay."""
        return self.cell_at(row, col).has_class("preview")

    def show_preview(
        self,
        word: str,
        row: int,
        col: int,
        vertical: bool,
        placed: set[tuple[int, int]] | None = None,
    ) -> None:
        """Display a word overlay; only its new letters get the green look."""
        self.clear_preview()
        self.preview_word = word
        for i, char in enumerate(word):
            cell_row, cell_col = (row + i, col) if vertical else (row, col + i)
            if not 0 <= cell_row < BOARD_SIZE or not 0 <= cell_col < BOARD_SIZE:
                self.clear_preview()
                return
            cell = self.cell_at(cell_row, cell_col)
            if (cell_row, cell_col) in (placed or set()):
                cell.add_class("preview")
            cell.update(char)
            self.preview_cells.append(cell)

    def clear_preview(self) -> None:
        self.preview_word = ""
        for cell in self.preview_cells:
            cell.remove_class("preview")
            tile = self.board.get(cell.row, cell.col)
            if tile == EMPTY:
                cell.show_empty()
            else:
                cell.update(tile)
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
        self,
        word: str,
        score: int,
        row: int,
        col: int,
        vertical: bool,
        joker_positions: list[int] | None = None,
    ) -> None:
        super().__init__(Static(f"{word}  {score}", classes="suggestion"))
        self.word = word
        self.score = score
        self.row = row
        self.col = col
        self.vertical = vertical
        self.joker_positions = joker_positions or []
        self.placed_cells: set[tuple[int, int]] = set()

    @property
    def display_word(self) -> str:
        """The word as it should be previewed, jokers made visible."""
        chars = list(self.word)
        for pos in self.joker_positions:
            if pos < len(chars):
                chars[pos] = JOKER
        return "".join(chars)

    @classmethod
    def from_play(cls, play: Play) -> SuggestionItem:
        """Build a suggestion item from a solver play."""
        item = cls(
            play.word,
            play.score,
            play.row,
            play.col,
            not play.horizontal,
            list(play.joker_positions),
        )
        item.placed_cells = {(r, c) for r, c, _ in play.placed}
        return item


class SuggestionList(ListView):
    """Suggestions list; its overlay exists only while it has focus."""

    class Blurred(Message):
        """Posted when the list loses focus, to clear the overlay."""

    def on_blur(self, event: Blur) -> None:
        event.stop()
        self.post_message(self.Blurred())


class ScrabbleApp(App):
    """Main application: board and toggleable suggestions panel."""

    TITLE = "terminal-scrabble"
    CSS_PATH = "terminal_scrabble.tcss"

    BINDINGS: ClassVar[list[BindingType]] = [
        Binding("ctrl+q", "quit", "Quit"),
        Binding("ctrl+s", "toggle_suggestions", "Suggestions"),
        Binding("ctrl+v", "toggle_vertical", "Vertical", show=False),
        Binding("tab", "app.focus_next", "Focus next", show=False),
    ]

    def __init__(self, dict_path: str | None = None) -> None:
        super().__init__()
        self.board_widget = BoardGrid()
        self.dict_path = dict_path or get_dict_path()
        self.dictionary = load_dictionary(self.dict_path)
        self.status_message = ""
        self.submitted_signature: tuple[str, str] | None = None

    def compose(self) -> ComposeResult:
        yield Header(show_clock=False)
        with Horizontal(id="body"):
            with Vertical(id="board-area"):
                yield self.board_widget
            with Vertical(id="side"):
                yield Label("Suggestions", id="side-title")
                yield SuggestionList(id="suggestions")
                yield Input(placeholder="letters: ABC*", id="side-input")
                yield Label("", id="side-status")
        yield Footer()

    def on_mount(self) -> None:
        self.set_status()
        self.board_widget.focus()

    def set_status(self, message: str = "") -> None:
        """Show dictionary state, or an ad-hoc message, in the sidebar."""
        if not message:
            message = (
                f"dictionary: {self.dict_path}"
                if self.dictionary
                else f"no dictionary at {self.dict_path}"
            )
        self.status_message = message
        self.refresh_status()

    def refresh_status(self) -> None:
        """Render the status line: base message plus the direction mode."""
        mode = "vertical" if self.board_widget.vertical else "horizontal"
        self.query_one("#side-status", Label).update(f"{self.status_message} | {mode}")

    def solve(self, letters: str, jokers: int) -> list[Play]:
        """Ask the Rust solver for every playable word, best first."""
        if self.dictionary is None or not (letters or jokers):
            return []
        grid = board_grid_string(self.board_widget.board)
        return list(self.dictionary.find_plays(grid, SEP, letters, jokers))

    def set_suggestions(self, plays: list[Play]) -> None:
        """Replace the suggestion list with the top plays."""
        suggestions = self.query_one("#suggestions", SuggestionList)
        suggestions.clear()
        for play in plays[:MAX_SUGGESTIONS]:
            suggestions.append(SuggestionItem.from_play(play))
        self.set_status(self.suggestions_status(len(plays)))
        if not plays:
            suggestions.append(ListItem(Static("no plays found", classes="suggestion")))

    def suggestions_status(self, total: int) -> str:
        """Status line describing how many plays are shown."""
        if not total:
            return "no plays found"
        if total > MAX_SUGGESTIONS:
            return f"showing top {MAX_SUGGESTIONS} of {total} plays"
        return f"{total} plays"

    def action_toggle_suggestions(self) -> None:
        """Show or hide the suggestions sidebar."""
        self.query_one("#side").toggle_class("hidden")

    def action_toggle_vertical(self) -> None:
        """Switch between horizontal and vertical placement."""
        self.board_widget.vertical = not self.board_widget.vertical
        self.refresh_status()

    def on_key(self, event: Key) -> None:
        if not self.board_widget.has_focus:
            return
        if event.key == "backspace":
            self.board_widget.backspace()
            self.refresh_input_state()
            return
        if len(event.key) != 1:
            return
        char = event.key.upper()
        if not char.isalpha() and char != "*":
            return
        self.board_widget.place(char)
        self.board_widget.advance()
        self.refresh_input_state()

    def rack_signature(self) -> tuple[str, str]:
        """What the last solve depends on: the rack and the board."""
        rack = self.query_one("#side-input", Input).value
        return rack, board_grid_string(self.board_widget.board)

    def refresh_input_state(self) -> None:
        """Colour the rack input: green when matching the last solve."""
        input_widget = self.query_one("#side-input", Input)
        state = self.rack_state()
        input_widget.set_class(state == "fresh", "fresh")
        input_widget.set_class(state == "stale", "stale")

    def rack_state(self) -> str:
        """`fresh` when unchanged since the solve, `stale` otherwise."""
        if self.submitted_signature is None:
            return "neutral"
        if self.rack_signature() == self.submitted_signature:
            return "fresh"
        return "stale"

    @on(Input.Submitted, "#side-input")
    def on_letters_submitted(self, event: Input.Submitted) -> None:
        """Solve for the submitted rack and refresh the suggestions."""
        letters, jokers = parse_rack(event.value)
        try:
            plays = self.solve(letters, jokers)
        except ValueError as e:
            plays = []
            self.set_suggestions(plays)
            self.set_status(str(e))
        else:
            self.set_suggestions(plays)
        self.submitted_signature = self.rack_signature()
        self.refresh_input_state()
        self.query_one("#suggestions", SuggestionList).focus()

    @on(Input.Changed, "#side-input")
    def on_rack_changed(self, event: Input.Changed) -> None:
        """The rack no longer matches the last solve."""
        event.stop()
        self.refresh_input_state()

    @on(Cell.Clicked)
    def on_cell_clicked(self, event: Cell.Clicked) -> None:
        self.board_widget.focus()

    @on(SuggestionList.Blurred)
    def on_suggestions_blurred(self) -> None:
        """The overlay only exists while the word list has focus."""
        self.board_widget.clear_preview()

    @on(ListView.Highlighted, "#suggestions")
    def on_suggestion_highlighted(self, event: ListView.Highlighted) -> None:
        item = event.item
        if not isinstance(item, SuggestionItem):
            self.board_widget.clear_preview()
            return
        if event.control.has_focus:
            self.board_widget.show_preview(
                item.display_word,
                item.row,
                item.col,
                item.vertical,
                item.placed_cells,
            )


def main() -> None:
    """Entry point for the TUI."""
    ScrabbleApp().run()


if __name__ == "__main__":
    main()
