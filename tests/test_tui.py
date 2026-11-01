"""Tests for the TUI application logic using textual's pilot."""

from terminal_scrabble.tui import RACK_SIZE, ScrabbleApp


async def test_rack_starts_empty() -> None:
    app = ScrabbleApp()
    async with app.run_test() as pilot:
        assert app.rack == []
        await pilot.pause()


async def test_letters_input_fills_rack() -> None:
    app = ScrabbleApp()
    async with app.run_test() as pilot:
        await pilot.click("#bottom Input")
        await pilot.press(*"ABC*")
        await pilot.press("enter")
        assert app.rack == ["A", "B", "C", "*"]
        await pilot.pause()


async def test_rack_capped_at_seven() -> None:
    app = ScrabbleApp()
    async with app.run_test() as pilot:
        await pilot.click("#bottom Input")
        await pilot.press(*"ABCDEFGHIJ")
        await pilot.press("enter")
        assert len(app.rack) == RACK_SIZE
        await pilot.pause()


async def test_typing_letter_removes_from_rack_and_places() -> None:
    app = ScrabbleApp()
    async with app.run_test() as pilot:
        app.rack = ["A", "B", "C"]
        app.refresh_rack()
        app.board_widget.focus()
        await pilot.press("a")
        assert app.rack == ["B", "C"]
        assert app.board_widget.board.get(0, 0) == "A"
        await pilot.pause()


async def test_typing_letter_not_in_rack_is_ignored() -> None:
    app = ScrabbleApp()
    async with app.run_test() as pilot:
        app.rack = ["A"]
        app.refresh_rack()
        app.board_widget.focus()
        await pilot.press("z")
        assert app.rack == ["A"]
        assert app.board_widget.board.get(0, 0) == "+"
        await pilot.pause()


async def test_lowercase_advances_horizontally() -> None:
    app = ScrabbleApp()
    async with app.run_test() as pilot:
        app.rack = ["A", "B"]
        app.refresh_rack()
        app.board_widget.focus()
        await pilot.press("a")
        await pilot.press("b")
        assert app.board_widget.board.get(0, 0) == "A"
        assert app.board_widget.board.get(0, 1) == "B"
        await pilot.pause()


async def test_uppercase_advances_vertically() -> None:
    app = ScrabbleApp()
    async with app.run_test() as pilot:
        app.rack = ["A", "B"]
        app.refresh_rack()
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
