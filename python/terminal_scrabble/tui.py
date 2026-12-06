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
from textual.screen import ModalScreen
from textual.widgets import (
    Button,
    Footer,
    Header,
    Input,
    Label,
    ListItem,
    ListView,
    Static,
)

from terminal_scrabble._rust import Play, SolverDictionary
from terminal_scrabble.cli import get_dict_path
from terminal_scrabble.grid import BOARD_SIZE, EMPTY, JOKER, Board
from terminal_scrabble.validation import (
    live_invalid_cells,
    strict_invalid_cells,
    structural_problems,
    unknown_word_runs,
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

    class Blurred(Message):
        """Posted when the board loses focus."""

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

    def on_blur(self, event: Blur) -> None:
        event.stop()
        self.post_message(self.Blurred())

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


class DialogScreen(ModalScreen[bool]):
    """Base overlay dialog: a message and a row of buttons."""

    def __init__(self, message: str) -> None:
        super().__init__()
        self.dialog_message = message

    def compose(self) -> ComposeResult:
        with Vertical(id="dialog"):
            yield Label(self.dialog_message, id="dialog-message")
            with Horizontal(id="dialog-buttons"):
                yield from self.buttons()

    def buttons(self) -> list[Button]:
        """The option buttons of the dialog."""
        raise NotImplementedError

    def on_mount(self) -> None:
        self.query("#dialog-buttons Button").first().focus()

    def _cycle_button(self, step: int) -> None:
        """Move the focus to the next (step=1) or previous (step=-1) button."""
        buttons = list(self.query("#dialog-buttons Button"))
        if not buttons:
            return
        focused = self.app.focused
        index = buttons.index(focused) if focused in buttons else -1
        buttons[(index + step) % len(buttons)].focus()

    def action_next_button(self) -> None:
        self._cycle_button(1)

    def action_prev_button(self) -> None:
        self._cycle_button(-1)


class UnknownWordScreen(DialogScreen):
    """An unknown word was played: continue anyway, or edit the board.

    The left/right arrows move between the two options, which are also
    clickable; `y` continues and `e` goes back to the board.
    """

    BINDINGS: ClassVar[list[BindingType]] = [
        Binding("left", "prev_button", "prev", show=False),
        Binding("right", "next_button", "next", show=False),
        Binding("y", "confirm", "yes", show=False),
        Binding("e", "edit", "edit board", show=False),
    ]

    def __init__(self, words: list[str]) -> None:
        quoted = ", ".join(f'"{word}"' for word in words)
        noun, verb = ("word", "doesn't") if len(words) == 1 else ("words", "don't")
        super().__init__(
            f"the {noun} {quoted} {verb} exist, do you want to continue anyway ?"
        )
        self.words = words

    def buttons(self) -> list[Button]:
        return [Button("yes", id="dialog-yes"), Button("edit board", id="dialog-edit")]

    def action_confirm(self) -> None:
        self.dismiss(True)

    def action_edit(self) -> None:
        self.dismiss(False)

    @on(Button.Pressed, "#dialog-yes")
    def on_yes_pressed(self, event: Button.Pressed) -> None:
        event.stop()
        self.dismiss(True)

    @on(Button.Pressed, "#dialog-edit")
    def on_edit_pressed(self, event: Button.Pressed) -> None:
        event.stop()
        self.dismiss(False)


class InvalidBoardScreen(DialogScreen):
    """Structural problem (flying word, no word on the middle): the only way
    out is back to the board. Tab stays inside the dialog."""

    BINDINGS: ClassVar[list[BindingType]] = [
        Binding("tab", "focus_back", "back to board", show=False),
        Binding("enter", "back", "back to board", show=False),
        Binding("escape", "back", "back to board", show=False),
        Binding("b", "back", "back to board", show=False),
    ]

    def __init__(self, problems: list[str]) -> None:
        super().__init__("current board is not valid: " + "; ".join(problems))
        self.problems = problems

    def buttons(self) -> list[Button]:
        return [Button("back to board", id="dialog-back")]

    def action_focus_back(self) -> None:
        self.query_one("#dialog-back", Button).focus()

    def action_back(self) -> None:
        self.dismiss(False)

    @on(Button.Pressed, "#dialog-back")
    def on_back_pressed(self, event: Button.Pressed) -> None:
        event.stop()
        self.dismiss(False)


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
        self.board_invalid_confirmed = False
        self._validation_dialog_open = False
        self._shutting_down = False
        self._warned_words: set[str] = set()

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
            self.refresh_validation()
            return
        if len(event.key) != 1:
            return
        char = event.key.upper()
        if not char.isalpha() and char != "*":
            return
        self.board_widget.place(char)
        self.board_widget.advance()
        self.refresh_input_state()
        self.refresh_validation()

    def invalid_cells(self) -> set[tuple[int, int]]:
        """The cells to mark red: strict once the user continued invalid."""
        board = self.board_widget.board
        if not self.board_invalid_confirmed:
            return live_invalid_cells(board, self.dictionary)
        invalid = strict_invalid_cells(board, self.dictionary)
        if not invalid:
            self.board_invalid_confirmed = False
            return live_invalid_cells(board, self.dictionary)
        return invalid

    def refresh_validation(self) -> None:
        """Give the invalid cells a red border."""
        invalid = self.invalid_cells()
        for cell in self.board_widget.cells:
            cell.set_class((cell.row, cell.col) in invalid, "invalid")

    @on(BoardGrid.Blurred)
    def on_board_blurred(self, event: BoardGrid.Blurred) -> None:
        """Validate the board when it loses focus: structural problems (flying
        word, no word on the middle) only allow going back to the board, while
        each unknown word is warned about only once."""
        if self._validation_dialog_open or self._shutting_down or not self.is_running:
            return
        board = self.board_widget.board
        problems = structural_problems(board)
        if problems:
            self._validation_dialog_open = True
            screen = InvalidBoardScreen(problems)
            self.push_screen(screen, self.on_invalid_board_answered)
            return
        unknown = [word for _, word in unknown_word_runs(board, self.dictionary)]
        fresh = [word for word in unknown if word not in self._warned_words]
        if not fresh:
            return
        self._warned_words.update(fresh)
        self._validation_dialog_open = True
        screen = UnknownWordScreen(fresh)
        self.push_screen(
            screen, lambda confirmed: self.on_unknown_word_answered(screen, confirmed)
        )

    def on_unknown_word_answered(
        self, screen: UnknownWordScreen, confirmed: bool | None
    ) -> None:
        """Apply the answer of the unknown-word dialog: continuing marks the
        invalid cells red, editing just puts the focus back on the grid."""
        self._validation_dialog_open = False
        self.board_invalid_confirmed = bool(confirmed)
        self.refresh_validation()
        if not confirmed:
            self.board_widget.focus()

    def on_invalid_board_answered(self, confirmed: bool | None) -> None:
        """The only way out of a structural problem is back to the board."""
        self._validation_dialog_open = False
        self.board_widget.focus()

    async def action_quit(self) -> None:
        """Quit, without popping the validation dialog on the way out."""
        self._shutting_down = True
        await super().action_quit()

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
