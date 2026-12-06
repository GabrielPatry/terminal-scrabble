"""Tests for the TUI application logic using textual's pilot."""

from pathlib import Path

from textual.geometry import Offset
from textual.widgets import Button, Input, Label, ListView

from terminal_scrabble._rust import Play
from terminal_scrabble.grid import Board
from terminal_scrabble.tui import (
    MAX_SUGGESTIONS,
    DialogScreen,
    InvalidBoardScreen,
    ScrabbleApp,
    SuggestionItem,
    UnknownWordScreen,
    board_grid_string,
    parse_rack,
)

DICT_PATH = str(Path(__file__).resolve().parent.parent / "test_dictionnary.txt")

CENTER = 7


def make_app() -> ScrabbleApp:
    return ScrabbleApp(dict_path=DICT_PATH)


def type_at_center(app: ScrabbleApp) -> None:
    """Move the board cursor to the middle cell (7, 7)."""
    app.board_widget.update_cursor(CENTER, CENTER)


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
        type_at_center(app)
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
        type_at_center(app)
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
        type_at_center(app)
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
        type_at_center(app)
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
        type_at_center(app)
        await pilot.press("a", "b")
        app.query_one("#side-input", Input).focus()
        await pilot.press(*"C", "enter")
        await pilot.pause()
        app.query_one("#suggestions", ListView).focus()
        await pilot.press("down")
        await pilot.pause()
        item = app.query_one("#suggestions", ListView).query(SuggestionItem)[0]
        overlay = {c.row * 15 + c.col for c in app.board_widget.preview_cells}
        if item.vertical:
            expected = {(item.row + i) * 15 + item.col for i in range(len(item.word))}
        else:
            expected = {item.row * 15 + item.col + i for i in range(len(item.word))}
        assert overlay == expected
        await pilot.pause()


async def test_preview_green_only_on_new_letters() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        type_at_center(app)
        await pilot.press("a", "b")
        app.query_one("#side-input", Input).focus()
        await pilot.press(*"C", "enter")
        await pilot.pause()
        app.query_one("#suggestions", ListView).focus()
        await pilot.press("down")
        await pilot.pause()
        # the first play is ABC at (7, 7): only the new C at (7, 9) is green
        assert not app.board_widget.is_preview(7, 7)
        assert not app.board_widget.is_preview(7, 8)
        assert app.board_widget.is_preview(7, 9)
        await pilot.pause()


async def test_focusing_board_clears_overlay_before_typing() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        type_at_center(app)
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
        type_at_center(app)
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
        type_at_center(app)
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
        type_at_center(app)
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


async def test_typing_valid_word_has_no_red_border() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        type_at_center(app)
        await pilot.press("a", "b")
        await pilot.pause()
        assert app.board_widget.board.get(7, 7) == "A"
        assert not app.board_widget.cell_at(7, 7).has_class("invalid")
        assert not app.board_widget.cell_at(7, 8).has_class("invalid")
        await pilot.pause()


async def test_typing_non_radical_marks_cells_red() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        type_at_center(app)
        await pilot.press("a", "b", "x")  # ABX is not a radical
        await pilot.pause()
        assert app.board_widget.cell_at(7, 7).has_class("invalid")
        assert app.board_widget.cell_at(7, 8).has_class("invalid")
        assert app.board_widget.cell_at(7, 9).has_class("invalid")
        await pilot.pause()


async def test_backspace_clears_red_border() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        type_at_center(app)
        await pilot.press("a", "b", "x")
        await pilot.pause()
        assert app.board_widget.cell_at(7, 9).has_class("invalid")
        await pilot.press("backspace")  # back to AB, a word
        await pilot.pause()
        assert not any(cell.has_class("invalid") for cell in app.board_widget.cells)
        await pilot.pause()


async def test_typing_off_center_marks_red() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("a", "b")  # at (0, 0) and (0, 1): no letter on the middle
        await pilot.pause()
        assert app.board_widget.cell_at(0, 0).has_class("invalid")
        assert app.board_widget.cell_at(0, 1).has_class("invalid")
        await pilot.pause()


async def test_blur_with_valid_board_shows_no_dialog() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        type_at_center(app)
        await pilot.press("a", "b")
        app.query_one("#side-input", Input).focus()
        await pilot.pause()
        assert not isinstance(app.screen, DialogScreen)
        await pilot.pause()


async def test_blur_with_unknown_word_shows_unknown_word_dialog() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        type_at_center(app)
        await pilot.press("a", "b", "x")  # ABX is not a word
        await pilot.pause()
        app.query_one("#side-input", Input).focus()
        await pilot.pause()
        assert isinstance(app.screen, UnknownWordScreen)
        message = app.screen.query_one("#dialog-message", Label)
        assert str(message.render()) == (
            'the word "ABX" doesn\'t exist, do you want to continue anyway ?'
        )
        await pilot.pause()


async def test_unknown_word_dialog_continue_marks_red() -> None:
    # ABA is a valid radical while typing (no red), but not a word: after
    # continuing on the dialog, its letters turn red
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        type_at_center(app)
        await pilot.press("a", "b", "a")
        await pilot.pause()
        assert not app.board_widget.cell_at(7, 7).has_class("invalid")
        app.query_one("#side-input", Input).focus()
        await pilot.pause()
        assert isinstance(app.screen, UnknownWordScreen)
        await pilot.press("y")
        await pilot.pause()
        assert not isinstance(app.screen, DialogScreen)
        assert app.board_widget.cell_at(7, 7).has_class("invalid")
        assert app.board_widget.cell_at(7, 8).has_class("invalid")
        assert app.board_widget.cell_at(7, 9).has_class("invalid")
        await pilot.pause()


async def test_unknown_word_dialog_edit_board_focuses_grid() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        type_at_center(app)
        await pilot.press("a", "b", "a")  # ABA: radical, not a word
        await pilot.pause()
        app.query_one("#side-input", Input).focus()
        await pilot.pause()
        assert isinstance(app.screen, UnknownWordScreen)
        await pilot.press("e")
        await pilot.pause()
        assert not isinstance(app.screen, DialogScreen)
        # the board is kept as-is and the focus is back on the grid
        assert app.board_widget.board.get(7, 7) == "A"
        assert app.board_widget.board.get(7, 8) == "B"
        assert app.board_widget.board.get(7, 9) == "A"
        assert app.board_widget.has_focus
        assert not any(cell.has_class("invalid") for cell in app.board_widget.cells)
        await pilot.pause()


async def test_unknown_word_dialog_arrows_move_between_buttons() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        type_at_center(app)
        await pilot.press("a", "b", "x")
        app.query_one("#side-input", Input).focus()
        await pilot.pause()
        assert isinstance(app.screen, UnknownWordScreen)
        yes = app.screen.query_one("#dialog-yes", Button)
        edit = app.screen.query_one("#dialog-edit", Button)
        assert app.focused is yes
        await pilot.press("right")
        await pilot.pause()
        assert app.focused is edit
        await pilot.press("left")
        await pilot.pause()
        assert app.focused is yes
        # clicking the edit button also works
        await pilot.click(offset=Offset(edit.region.x + 1, edit.region.y + 1))
        await pilot.pause()
        assert not isinstance(app.screen, DialogScreen)
        assert app.board_widget.has_focus
        await pilot.pause()


async def test_unknown_word_warned_only_once_per_word() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        type_at_center(app)
        await pilot.press("a", "b", "x")  # ABX: unknown
        app.query_one("#side-input", Input).focus()
        await pilot.pause()
        assert isinstance(app.screen, UnknownWordScreen)
        await pilot.press("y")
        await pilot.pause()
        # a second unknown word (AQ below the A) warns again, for AQ only
        app.board_widget.focus()
        app.board_widget.update_cursor(8, 7)
        await pilot.press("q")
        app.query_one("#side-input", Input).focus()
        await pilot.pause()
        assert isinstance(app.screen, UnknownWordScreen)
        message = str(app.screen.query_one("#dialog-message", Label).render())
        assert '"AQ"' in message
        assert '"ABX"' not in message
        await pilot.press("y")
        await pilot.pause()
        # both words already warned: no dialog anymore
        app.board_widget.focus()
        app.query_one("#side-input", Input).focus()
        await pilot.pause()
        assert not isinstance(app.screen, DialogScreen)
        await pilot.pause()


async def test_flying_word_shows_back_to_board_only() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        # BEC far from the center: a valid word, but flying
        app.board_widget.update_cursor(0, 0)
        await pilot.press("b", "e", "c")
        type_at_center(app)
        await pilot.press("a", "b")
        await pilot.pause()
        assert not any(cell.has_class("invalid") for cell in app.board_widget.cells)
        app.query_one("#side-input", Input).focus()
        await pilot.pause()
        assert isinstance(app.screen, InvalidBoardScreen)
        assert not isinstance(app.screen, UnknownWordScreen)
        message = str(app.screen.query_one("#dialog-message", Label).render())
        assert 'the word "BEC" is not linked to the other words' in message
        # the only option is "back to board"
        assert len(app.screen.query("#dialog-buttons Button")) == 1
        assert len(app.screen.query("#dialog-yes")) == 0
        await pilot.press("b")
        await pilot.pause()
        assert not isinstance(app.screen, DialogScreen)
        assert app.board_widget.has_focus
        assert app.board_widget.board.get(0, 0) == "B"
        assert app.board_widget.board.get(7, 7) == "A"
        await pilot.pause()


async def test_no_middle_shows_back_to_board_only_and_blocks_tab() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        await pilot.press("a", "b")  # at (0, 0): no word crosses the middle
        app.query_one("#side-input", Input).focus()
        await pilot.pause()
        assert isinstance(app.screen, InvalidBoardScreen)
        message = str(app.screen.query_one("#dialog-message", Label).render())
        assert "no word crosses the middle of the board" in message
        assert len(app.screen.query("#dialog-buttons Button")) == 1
        # tab does not give access to the other widgets: focus stays in the dialog
        back = app.screen.query_one("#dialog-back", Button)
        await pilot.press("tab")
        await pilot.pause()
        assert isinstance(app.screen, InvalidBoardScreen)
        assert app.focused is back
        await pilot.press("enter")
        await pilot.pause()
        assert not isinstance(app.screen, DialogScreen)
        assert app.board_widget.has_focus
        await pilot.pause()


async def test_structural_problem_takes_precedence_over_unknown_word() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        app.board_widget.update_cursor(0, 0)
        await pilot.press("b", "e", "c")  # flying word
        type_at_center(app)
        await pilot.press("a", "b", "x")  # ABX: unknown word
        app.query_one("#side-input", Input).focus()
        await pilot.pause()
        # the flying word leaves no choice: back to board, no "continue anyway"
        assert isinstance(app.screen, InvalidBoardScreen)
        assert not isinstance(app.screen, UnknownWordScreen)
        await pilot.press("b")
        await pilot.pause()
        assert app.board_widget.has_focus
        await pilot.pause()


async def test_fixing_the_board_after_continue_clears_red() -> None:
    app = make_app()
    async with app.run_test(size=(170, 60)) as pilot:
        app.board_widget.focus()
        type_at_center(app)
        await pilot.press("a", "b", "a")  # ABA: radical, not a word
        app.query_one("#side-input", Input).focus()
        await pilot.pause()
        assert isinstance(app.screen, UnknownWordScreen)
        await pilot.press("y")
        await pilot.pause()
        assert app.board_widget.cell_at(7, 7).has_class("invalid")
        app.board_widget.focus()
        app.board_widget.update_cursor(7, 10)
        await pilot.press("c")  # ABAC is a word
        await pilot.pause()
        assert not any(cell.has_class("invalid") for cell in app.board_widget.cells)
        await pilot.pause()
