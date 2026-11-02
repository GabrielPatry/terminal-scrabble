"""Tests for the TUI application logic using textual's pilot."""

from textual.widgets import Input, ListView

from terminal_scrabble.tui import PLACEHOLDER_SUGGESTIONS, RACK_SIZE, ScrabbleApp


async def test_rack_starts_empty() -> None:
    app = ScrabbleApp()
    async with app.run_test() as pilot:
        assert app.rack == []
        await pilot.pause()


async def test_letters_input_fills_rack() -> None:
    app = ScrabbleApp()
    async with app.run_test() as pilot:
        app.query_one("#rack-input", Input).focus()
        await pilot.pause()
        await pilot.press(*"ABC*")
        await pilot.press("enter")
        assert app.rack == ["A", "B", "C", "*"]
        await pilot.pause()


async def test_rack_capped_at_seven() -> None:
    app = ScrabbleApp()
    async with app.run_test() as pilot:
        app.query_one("#rack-input", Input).focus()
        await pilot.pause()
        await pilot.press(*"ABCDEFGHIJ")
        await pilot.press("enter")
        assert len(app.rack) == RACK_SIZE
        await pilot.pause()


async def test_typing_letter_places_without_touching_rack() -> None:
    app = ScrabbleApp()
    async with app.run_test() as pilot:
        app.rack = ["A", "B", "C"]
        app.refresh_rack()
        app.board_widget.focus()
        await pilot.press("a")
        assert app.rack == ["A", "B", "C"]
        assert app.board_widget.board.get(0, 0) == "A"
        await pilot.pause()


async def test_typing_any_letter_places() -> None:
    app = ScrabbleApp()
    async with app.run_test() as pilot:
        app.board_widget.focus()
        await pilot.press("z")
        assert app.board_widget.board.get(0, 0) == "Z"
        await pilot.pause()


async def test_lowercase_advances_horizontally() -> None:
    app = ScrabbleApp()
    async with app.run_test() as pilot:
        app.board_widget.focus()
        await pilot.press("a")
        await pilot.press("b")
        assert app.board_widget.board.get(0, 0) == "A"
        assert app.board_widget.board.get(0, 1) == "B"
        await pilot.pause()


async def test_uppercase_advances_vertically() -> None:
    app = ScrabbleApp()
    async with app.run_test() as pilot:
        app.board_widget.focus()
        await pilot.press(*"AB")
        assert app.board_widget.board.get(0, 0) == "A"
        assert app.board_widget.board.get(1, 0) == "B"
        await pilot.pause()


async def test_arrows_move_cursor() -> None:
    app = ScrabbleApp()
    async with app.run_test() as pilot:
        app.board_widget.focus()
        await pilot.press("right", "down")
        assert (app.board_widget.cursor_row, app.board_widget.cursor_col) == (1, 1)
        await pilot.pause()


async def test_cursor_clamped_to_board() -> None:
    app = ScrabbleApp()
    async with app.run_test() as pilot:
        app.board_widget.focus()
        await pilot.press("left", "up")
        assert (app.board_widget.cursor_row, app.board_widget.cursor_col) == (0, 0)
        await pilot.pause()


async def test_backspace_removes_letter() -> None:
    app = ScrabbleApp()
    async with app.run_test() as pilot:
        app.board_widget.focus()
        await pilot.press("a")
        await pilot.press("left", "backspace")
        assert app.board_widget.board.get(0, 0) == "+"
        await pilot.pause()


async def test_suggestion_highlight_previews_word() -> None:
    app = ScrabbleApp()
    async with app.run_test() as pilot:
        app.query_one("#suggestions", ListView).focus()
        await pilot.press("down")
        await pilot.pause()
        word, _ = PLACEHOLDER_SUGGESTIONS[1]
        assert app.board_widget.preview_word == word
        assert app.board_widget.preview_cells
        assert app.board_widget.preview_cells[0].has_class("preview")
        await pilot.pause()


async def test_suggestions_toggle() -> None:
    app = ScrabbleApp()
    async with app.run_test() as pilot:
        side = app.query_one("#side")
        assert side.display
        await pilot.press("ctrl+s")
        await pilot.pause()
        assert not side.display
        await pilot.press("ctrl+s")
        await pilot.pause()
        assert side.display


async def test_click_moves_cursor() -> None:
    from textual.geometry import Offset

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
