"""Tests for the TUI application logic using textual's pilot."""

from pathlib import Path

from textual.geometry import Offset
from textual.widgets import Input, Label, ListView

from terminal_scrabble._rust import Play
from terminal_scrabble.grid import Board
from terminal_scrabble.tui import (
    MAX_SUGGESTIONS,
    ScrabbleApp,
    SuggestionItem,
    board_grid_string,
    parse_rack,
)

DICT_PATH = str(Path(__file__).resolve().parent.parent / "test_dictionnary.txt")


def make_app() -> ScrabbleApp:
    return ScrabbleApp(dict_path=DICT_PATH)


def test_board_grid_string_is_row_lines() -> None:
    board = Board()
    board.place(0, 0, "A")
    board.place(1, 2, "B")
    grid = board_grid_string(board)
    rows = grid.split("|")
    assert len(rows) == 15
    assert rows[0].startswith("A+")
    assert rows[1].startswith("++B")


def test_parse_rack_splits_letters_and_jokers() -> None:
    assert parse_rack("abc*") == ("ABC", 1)
    assert parse_rack("**") == ("", 2)
    assert parse_rack("") == ("", 0)
    assert parse_rack("a1b") == ("AB", 0)


def test_suggestion_item_marks_jokers() -> None:
    item = SuggestionItem("CAB", 10, 0, 0, False, joker_positions=[0])
    assert item.display_word == "*AB"


async def test_bonus_cells_show_labels() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        board = app.board_widget
        corner = board.cell_at(0, 0)
        assert corner.has_class("bonus-tw")
        assert str(corner.render()) == "3W"
        center = board.cell_at(7, 7)
        assert center.has_class("bonus-dw")
        assert str(center.render()) == "2W"
        assert board.cell_at(0, 3).has_class("bonus-dl")
        assert str(board.cell_at(0, 3).render()) == "2L"
        assert board.cell_at(1, 5).has_class("bonus-tl")
        assert str(board.cell_at(1, 5).render()) == "3L"
        plain = board.cell_at(0, 1)
        assert not any(cls.startswith("bonus") for cls in plain.classes)
        assert str(plain.render()) == ""
        await pilot.pause()


async def test_tile_on_bonus_cell_hides_label_until_cleared() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("a")  # (0, 0) is a triple-word square
        await pilot.pause()
        cell = app.board_widget.cell_at(0, 0)
        assert cell.has_class("tile")
        assert cell.has_class("bonus-tw")
        assert str(cell.render()) == "A"
        await pilot.press("backspace")
        await pilot.pause()
        assert not cell.has_class("tile")
        assert str(cell.render()) == "3W"
        await pilot.pause()


async def test_suggestion_score_includes_word_bonus() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.query_one("#side-input", Input).focus()
        await pilot.press(*"AB", "enter")
        await pilot.pause()
        items = list(app.query_one("#suggestions", ListView).query(SuggestionItem))
        # on an empty board every play covers the center (7, 7), a double
        # word: AB scores (1 + 3) * 2 = 8 instead of 4
        ab = [item for item in items if item.word == "AB"]
        assert ab
        assert all(item.score == 8 for item in ab)
        await pilot.pause()


async def test_typing_letter_places_on_board() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("z")
        await pilot.pause()
        assert app.board_widget.board.get(0, 0) == "Z"
        await pilot.pause()


async def test_lowercase_advances_horizontally() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("a")
        await pilot.press("b")
        await pilot.pause()
        assert app.board_widget.board.get(0, 0) == "A"
        assert app.board_widget.board.get(0, 1) == "B"
        await pilot.pause()


async def test_uppercase_letters_also_follow_mode() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press(*"AB")
        await pilot.pause()
        assert app.board_widget.board.get(0, 0) == "A"
        assert app.board_widget.board.get(0, 1) == "B"
        await pilot.pause()


async def test_arrows_move_cursor() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("right", "down")
        await pilot.pause()
        assert (app.board_widget.cursor_row, app.board_widget.cursor_col) == (1, 1)
        await pilot.pause()


async def test_cursor_clamped_to_board() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("left", "up")
        await pilot.pause()
        assert (app.board_widget.cursor_row, app.board_widget.cursor_col) == (0, 0)
        await pilot.pause()


async def test_backspace_steps_left_and_removes_letter() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("a", "b")
        await pilot.press("backspace")
        await pilot.pause()
        assert (app.board_widget.cursor_row, app.board_widget.cursor_col) == (0, 1)
        assert app.board_widget.board.get(0, 1) == "+"
        assert app.board_widget.board.get(0, 0) == "A"
        await pilot.press("backspace")
        await pilot.pause()
        assert app.board_widget.board.get(0, 0) == "+"
        assert (app.board_widget.cursor_row, app.board_widget.cursor_col) == (0, 0)
        await pilot.pause()


async def test_vertical_mode_types_and_deletes_upwards() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("ctrl+v")
        await pilot.pause()
        assert app.board_widget.vertical
        await pilot.press("a", "b")
        await pilot.pause()
        assert app.board_widget.board.get(0, 0) == "A"
        assert app.board_widget.board.get(1, 0) == "B"
        await pilot.press("backspace")
        await pilot.pause()
        assert (app.board_widget.cursor_row, app.board_widget.cursor_col) == (1, 0)
        assert app.board_widget.board.get(1, 0) == "+"
        assert app.board_widget.board.get(0, 0) == "A"
        await pilot.pause()


async def test_vertical_mode_toggles_back_to_horizontal() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("ctrl+v", "ctrl+v")
        await pilot.pause()
        assert not app.board_widget.vertical
        await pilot.press("a", "b")
        await pilot.pause()
        assert app.board_widget.board.get(0, 1) == "B"
        await pilot.press("backspace")
        await pilot.pause()
        assert (app.board_widget.cursor_row, app.board_widget.cursor_col) == (0, 1)
        assert app.board_widget.board.get(0, 1) == "+"


async def test_status_shows_direction_mode() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        label = app.query_one("#side-status", Label)
        assert "horizontal" in str(label.render())
        await pilot.press("ctrl+v")
        await pilot.pause()
        assert "vertical" in str(label.render())
        await pilot.pause()


async def test_submitting_rack_populates_suggestions() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("a", "b")
        app.query_one("#side-input", Input).focus()
        await pilot.press(*"C", "enter")
        await pilot.pause()
        words = [
            item.word
            for item in app.query_one("#suggestions", ListView).query(SuggestionItem)
        ]
        assert "ABC" in words
        await pilot.pause()


async def test_suggestions_sorted_best_first() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("a", "b")
        app.query_one("#side-input", Input).focus()
        await pilot.press(*"AC", "enter")
        await pilot.pause()
        items = app.query_one("#suggestions", ListView).query(SuggestionItem)
        scores = [item.score for item in items]
        assert scores == sorted(scores, reverse=True)
        await pilot.pause()


async def test_empty_rack_shows_no_plays() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.query_one("#side-input", Input).focus()
        await pilot.press("enter")
        await pilot.pause()
        assert not app.query_one("#suggestions", ListView).query(SuggestionItem)
        await pilot.pause()


async def test_missing_dictionary_shows_status() -> None:
    app = ScrabbleApp(dict_path="nope.txt")
    async with app.run_test(size=(170, 60)) as pilot:
        assert app.dictionary is None
        await pilot.pause()
        assert "no dictionary" in app.status_message
        await pilot.pause()


async def test_suggestion_highlight_shows_overlay_at_position() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("a", "b")
        app.query_one("#side-input", Input).focus()
        await pilot.press(*"C", "enter")
        await pilot.pause()
        app.query_one("#suggestions", ListView).focus()
        await pilot.press("down")
        await pilot.pause()
        item = app.query_one("#suggestions", ListView).query(SuggestionItem)[0]
        assert app.board_widget.preview_word == item.display_word
        assert app.board_widget.preview_cells[0].row == item.row
        assert app.board_widget.preview_cells[0].col == item.col
        if item.vertical:
            assert len({c.col for c in app.board_widget.preview_cells}) == 1
        else:
            assert len({c.row for c in app.board_widget.preview_cells}) == 1
        await pilot.pause()


async def test_click_clears_overlay() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("a", "b")
        app.query_one("#side-input", Input).focus()
        await pilot.press(*"C", "enter")
        await pilot.pause()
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
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("a", "b")
        app.query_one("#side-input", Input).focus()
        await pilot.press(*"C", "enter")
        await pilot.pause()
        app.query_one("#suggestions", ListView).focus()
        await pilot.press("down")
        await pilot.pause()
        overlay = {c.row * 15 + c.col for c in app.board_widget.preview_cells}
        assert 0 in overlay and 1 in overlay
        await pilot.pause()


async def test_preview_green_only_on_new_letters() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("a", "b")
        app.query_one("#side-input", Input).focus()
        await pilot.press(*"C", "enter")
        await pilot.pause()
        app.query_one("#suggestions", ListView).focus()
        await pilot.press("down")
        await pilot.pause()
        assert not app.board_widget.is_preview(0, 0)
        assert not app.board_widget.is_preview(0, 1)
        assert app.board_widget.is_preview(0, 2)
        await pilot.pause()


async def test_focusing_board_clears_overlay_before_typing() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("a", "b")
        app.query_one("#side-input", Input).focus()
        await pilot.press(*"C", "enter")
        await pilot.pause()
        app.query_one("#suggestions", ListView).focus()
        await pilot.press("down")
        await pilot.pause()
        cell = next(c for c in app.board_widget.preview_cells if c.has_class("preview"))
        row, col = cell.row, cell.col
        assert app.board_widget.is_preview(row, col)
        app.board_widget.focus()
        await pilot.pause()
        assert not app.board_widget.is_preview(row, col)
        app.board_widget.cursor_row, app.board_widget.cursor_col = row, col
        await pilot.press("q")
        await pilot.pause()
        assert app.board_widget.board.get(row, col) == "Q"


async def test_click_moves_cursor() -> None:
    app = make_app()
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
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        side = app.query_one("#side")
        assert side.display
        await pilot.press("ctrl+s")
        await pilot.pause()
        assert not side.display
        await pilot.press("ctrl+s")
        await pilot.pause()
        assert side.display


async def test_letters_input_keeps_rack_after_enter() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.query_one("#side-input", Input).focus()
        await pilot.press(*"ABC*")
        await pilot.press("enter")
        await pilot.pause()
        assert app.query_one("#side-input", Input).value == "ABC*"


async def test_input_fresh_after_solve_then_stale_on_change() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("a", "b")
        app.query_one("#side-input", Input).focus()
        await pilot.press(*"C", "enter")
        await pilot.pause()
        rack_input = app.query_one("#side-input", Input)
        assert rack_input.has_class("fresh")
        assert not rack_input.has_class("stale")
        rack_input.focus()
        await pilot.press("D")
        await pilot.pause()
        assert rack_input.has_class("stale")
        assert not rack_input.has_class("fresh")


async def test_input_stale_when_board_changes() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("a", "b")
        app.query_one("#side-input", Input).focus()
        await pilot.press(*"C", "enter")
        await pilot.pause()
        app.board_widget.focus()
        await pilot.press("c")
        await pilot.pause()
        rack_input = app.query_one("#side-input", Input)
        assert rack_input.has_class("stale")
        assert not rack_input.has_class("fresh")


async def test_suggestions_limited_to_max() -> None:
    app = make_app()
    plays = [
        Play(f"W{i}", 100 - i, 0, 0, True, [], [(0, i, "A")])
        for i in range(MAX_SUGGESTIONS + 10)
    ]
    async with app.run_test(size=(170, 60)) as pilot:
        app.set_suggestions(plays)
        await pilot.pause()
        assert (
            len(app.query_one("#suggestions").query(SuggestionItem)) == MAX_SUGGESTIONS
        )
        assert (
            app.status_message == f"showing top {MAX_SUGGESTIONS} of {len(plays)} plays"
        )


async def test_overlay_clears_when_list_loses_focus() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("a", "b")
        app.query_one("#side-input", Input).focus()
        await pilot.press(*"C", "enter")
        await pilot.pause()
        app.query_one("#suggestions", ListView).focus()
        await pilot.press("down")
        await pilot.pause()
        assert app.board_widget.preview_word
        app.board_widget.focus()
        await pilot.pause()
        assert app.board_widget.preview_word == ""
        assert not app.board_widget.preview_cells
