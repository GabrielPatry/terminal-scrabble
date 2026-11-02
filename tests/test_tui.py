"""Tests for the TUI application logic using textual's pilot."""

from textual.geometry import Offset
from textual.widgets import Input, ListView

from terminal_scrabble.tui import PLACEHOLDER_SUGGESTIONS, ScrabbleApp


async def test_typing_letter_places_on_board() -> None:
    app = ScrabbleApp()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("z")
        await pilot.pause()
        assert app.board_widget.board.get(0, 0) == "Z"
        await pilot.pause()


async def test_lowercase_advances_horizontally() -> None:
    app = ScrabbleApp()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("a")
        await pilot.press("b")
        await pilot.pause()
        assert app.board_widget.board.get(0, 0) == "A"
        assert app.board_widget.board.get(0, 1) == "B"
        await pilot.pause()


async def test_uppercase_advances_vertically() -> None:
    app = ScrabbleApp()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press(*"AB")
        await pilot.pause()
        assert app.board_widget.board.get(0, 0) == "A"
        assert app.board_widget.board.get(1, 0) == "B"
        await pilot.pause()


async def test_arrows_move_cursor() -> None:
    app = ScrabbleApp()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("right", "down")
        await pilot.pause()
        assert (app.board_widget.cursor_row, app.board_widget.cursor_col) == (1, 1)
        await pilot.pause()


async def test_cursor_clamped_to_board() -> None:
    app = ScrabbleApp()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("left", "up")
        await pilot.pause()
        assert (app.board_widget.cursor_row, app.board_widget.cursor_col) == (0, 0)
        await pilot.pause()


async def test_backspace_removes_letter() -> None:
    app = ScrabbleApp()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("a")
        await pilot.press("left", "backspace")
        await pilot.pause()
        assert app.board_widget.board.get(0, 0) == "+"
        await pilot.pause()


async def test_suggestion_highlight_shows_overlay_at_position() -> None:
    app = ScrabbleApp()
    async with app.run_test(size=(170, 60)) as pilot:
        app.query_one("#suggestions", ListView).focus()
        await pilot.press("down")
        await pilot.pause()
        word, _, row, col, vertical = PLACEHOLDER_SUGGESTIONS[1]
        assert app.board_widget.preview_word == word
        assert app.board_widget.preview_cells[0].row == row
        assert app.board_widget.preview_cells[0].col == col
        if vertical:
            assert len({c.col for c in app.board_widget.preview_cells}) == 1
        else:
            assert len({c.row for c in app.board_widget.preview_cells}) == 1
        await pilot.pause()


async def test_click_clears_overlay() -> None:
    app = ScrabbleApp()
    async with app.run_test(size=(170, 60)) as pilot:
        app.query_one("#suggestions", ListView).focus()
        await pilot.press("down")
        await pilot.pause()
        assert app.board_widget.preview_word
        cell = app.board_widget.cell_at(2, 2)
        await pilot.click(offset=Offset(cell.region.x + 1, cell.region.y + 1))
        await pilot.pause()
        assert app.board_widget.preview_word == ""
        assert not app.board_widget.preview_cells
        await pilot.pause()


async def test_overlay_covers_played_letters() -> None:
    app = ScrabbleApp()
    async with app.run_test(size=(170, 60)) as pilot:
        _, _, row, col, _ = PLACEHOLDER_SUGGESTIONS[2]
        app.board_widget.focus()
        await pilot.press("a")
        await pilot.pause()
        # highlight suggestion 2; its overlay includes (row, col)
        app.query_one("#suggestions", ListView).focus()
        for _ in range(2):
            await pilot.press("down")
        await pilot.pause()
        assert app.board_widget.is_preview(row, col)
        await pilot.pause()


async def test_focusing_board_clears_overlay_before_typing() -> None:
    app = ScrabbleApp()
    async with app.run_test(size=(170, 60)) as pilot:
        _, _, row, col, _ = PLACEHOLDER_SUGGESTIONS[1]
        app.query_one("#suggestions", ListView).focus()
        await pilot.press("down")
        await pilot.pause()
        assert app.board_widget.is_preview(row, col)
        app.board_widget.focus()
        await pilot.pause()
        assert not app.board_widget.is_preview(row, col)
        app.board_widget.cursor_row, app.board_widget.cursor_col = row, col
        await pilot.press("q")
        await pilot.pause()
        assert app.board_widget.board.get(row, col) == "Q"


async def test_click_moves_cursor() -> None:
    app = ScrabbleApp()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        cell = app.board_widget.cell_at(4, 6)
        await pilot.click(offset=Offset(cell.region.x + 1, cell.region.y + 1))
        await pilot.pause()
        assert (app.board_widget.cursor_row, app.board_widget.cursor_col) == (4, 6)
        await pilot.press("a")
        await pilot.pause()
        assert app.board_widget.board.get(4, 6) == "A"


async def test_suggestions_toggle() -> None:
    app = ScrabbleApp()
    async with app.run_test(size=(170, 60)) as pilot:
        side = app.query_one("#side")
        assert side.display
        await pilot.press("ctrl+s")
        await pilot.pause()
        assert not side.display
        await pilot.press("ctrl+s")
        await pilot.pause()
        assert side.display


async def test_letters_input_in_side_panel() -> None:
    app = ScrabbleApp()
    async with app.run_test(size=(170, 60)) as pilot:
        app.query_one("#side-input", Input).focus()
        await pilot.press(*"ABC*")
        await pilot.press("enter")
        await pilot.pause()
        assert app.query_one("#side-input", Input).value == ""


async def test_overlay_clears_when_list_loses_focus() -> None:
    app = ScrabbleApp()
    async with app.run_test(size=(170, 60)) as pilot:
        app.query_one("#suggestions", ListView).focus()
        await pilot.press("down")
        await pilot.pause()
        assert app.board_widget.preview_word
        app.board_widget.focus()
        await pilot.pause()
        assert app.board_widget.preview_word == ""
        assert not app.board_widget.preview_cells
