"""Minimal retro-styled TUI for terminal-scrabble."""

from __future__ import annotations

from typing import ClassVar

from textual import on
from textual.app import App, ComposeResult
from textual.binding import Binding, BindingType
from textual.containers import Horizontal, Vertical
from textual.events import Key
from textual.widgets import Footer, Header, Input, Label, Static

from terminal_scrabble.grid import BOARD_SIZE, Board

RACK_SIZE = 7
RACK_EMPTY = "."
PLACEHOLDER_SUGGESTIONS = [
    ("QWERTY", 22),
    ("OXYGEN", 17),
    ("ZEPHYR", 23),
    ("JOKER", 15),
    ("BLIMP", 11),
    ("QUARTZ", 24),
    ("MYTH", 12),
]


class BoardWidget(Static):
    """The 15x15 board: cursor navigation and tile placement."""

    can_focus = True

    BINDINGS: ClassVar[list[BindingType]] = [
        Binding("up", "cursor_up", "up", show=False),
        Binding("down", "cursor_down", "down", show=False),
        Binding("left", "cursor_left", "left", show=False),
        Binding("right", "cursor_right", "right", show=False),
    ]

    def __init__(self) -> None:
        super().__init__()
        self.board = Board()
        self.cursor_row = 0
        self.cursor_col = 0

    def on_mount(self) -> None:
        self.refresh_display()

    def refresh_display(self) -> None:
        self.update(self.render_board())

    def render_board(self) -> str:
        lines: list[str] = []
        for row in range(BOARD_SIZE):
            line = ""
            for col in range(BOARD_SIZE):
                char = self.board.get(row, col)
                if (row, col) == (self.cursor_row, self.cursor_col):
                    char = f"[reverse]{char}[/reverse]"
                line += f" {char} "
            lines.append(line)
        return "\n".join(lines)

    def move_cursor(self, drow: int, dcol: int) -> None:
        new_row = min(max(self.cursor_row + drow, 0), BOARD_SIZE - 1)
        new_col = min(max(self.cursor_col + dcol, 0), BOARD_SIZE - 1)
        self.cursor_row, self.cursor_col = new_row, new_col
        self.refresh_display()

    def place(self, tile: str) -> None:
        self.board.place(self.cursor_row, self.cursor_col, tile)
        self.refresh_display()

    def advance(self, vertical: bool) -> None:
        self.move_cursor(1, 0) if vertical else self.move_cursor(0, 1)

    def action_cursor_up(self) -> None:
        self.move_cursor(-1, 0)

    def action_cursor_down(self) -> None:
        self.move_cursor(1, 0)

    def action_cursor_left(self) -> None:
        self.move_cursor(0, -1)

    def action_cursor_right(self) -> None:
        self.move_cursor(0, 1)


class Suggestions(Static):
    """Left panel listing suggested words (placeholder data for now)."""

    def on_mount(self) -> None:
        lines = [f"{word:<8}{score:>4}" for word, score in PLACEHOLDER_SUGGESTIONS]
        self.update("\n".join(lines))


class RackWidget(Static):
    """Bottom rack display for the player's current tiles."""

    def refresh_tiles(self, rack: list[str]) -> None:
        tiles = rack + [RACK_EMPTY] * (RACK_SIZE - len(rack))
        self.update("Rack: " + " ".join(tiles))


class ScrabbleApp(App):
    """Main application: board, suggestions, rack and letters input."""

    TITLE = "terminal-scrabble"
    CSS = """
    Screen { layout: horizontal; }
    #left { width: 20; border: round #888; padding: 0 1; }
    #right { layout: vertical; }
    #board { border: round #888; padding: 0 1; width: 1fr; }
    #bottom { height: auto; border: round #888; padding: 0 1; }
    """

    BINDINGS: ClassVar[list[BindingType]] = [
        Binding("ctrl+q", "quit", "Quit"),
    ]

    def __init__(self) -> None:
        super().__init__()
        self.rack: list[str] = []
        self.board_widget = BoardWidget()

    def compose(self) -> ComposeResult:
        yield Header(show_clock=False)
        with Horizontal():
            with Vertical(id="left"):
                yield Label("Suggestions")
                yield Suggestions()
            with Vertical(id="right"):
                yield self.board_widget
                with Vertical(id="bottom"):
                    yield RackWidget()
                    yield Input(placeholder="Type your letters: ABC*")
        yield Footer()

    def on_mount(self) -> None:
        self.board_widget.focus()
        self.refresh_rack()

    def refresh_rack(self) -> None:
        self.query_one(RackWidget).refresh_tiles(self.rack)

    def on_key(self, event: Key) -> None:
        if not self.board_widget.has_focus or len(event.key) != 1:
            return
        char = event.key.upper()
        if not char.isalpha() and char != "*":
            return
        if char not in self.rack:
            return
        vertical = event.key.isupper()
        self.rack.remove(char)
        self.board_widget.place(char)
        self.board_widget.advance(vertical)
        self.refresh_rack()

    @on(Input.Submitted)
    def on_letters_submitted(self, event: Input.Submitted) -> None:
        letters = event.value.upper()
        if not all(c.isalpha() or c == "*" for c in letters):
            self.notify("Letters only (A-Z or * for joker)")
            return
        self.rack = list(letters)[:RACK_SIZE]
        self.refresh_rack()
        event.input.value = ""
        self.board_widget.focus()


def main() -> None:
    """Entry point for the TUI."""
    ScrabbleApp().run()


if __name__ == "__main__":
    main()
