import marimo

__generated_with = "0.25.2"
app = marimo.App(width="medium")


@app.cell
def _():
    import marimo as mo

    mo.md(
        """
        # 2D Scrabble solver

        Walkthrough of the Rust module `terminal_scrabble._rust.SolverDictionary`,
        implementing the algorithm described in `2D_SOLVER.md`:

        1. the board is a **fixed-length string**, each line separated by a
           separator char (`'+'` means "no letter");
        2. for each line (rows and columns), find the **adjacent positions**
           (empty cells next to a tile);
        3. **one-letter placing investigation**: which letters can be placed on
           each adjacent cell consistently in both its row and its column —
           checked with a **dichotomic search** on the sorted dictionary;
        4. **full resolution**: for each playable position, find the free space
           and every dictionary word that fits it given the rack (jokers allowed);
        5. **score** each play (main word + cross words, jokers score 0) and sort
           by score.
        """
    )
    return (mo,)


@app.cell
def _(mo):
    from pathlib import Path

    from terminal_scrabble._rust import SolverDictionary

    paths = [Path("dictionnary.txt")]
    try:
        paths.append(Path(__file__).resolve().parent.parent / "dictionnary.txt")
    except NameError:
        pass
    dict_path = next(p for p in paths if p.exists())
    solver = SolverDictionary(str(dict_path))
    mo.md(f"Loaded **{len(solver.words):,}** words from `{dict_path.name}`.")
    return (solver,)


@app.cell
def _(mo, solver):
    # Step 1: the grid as a fixed-length string, lines joined by a separator.
    # The example board from 2D_SOLVER.md ('+' = no letter):
    #   + + + I +
    #   + H A L +
    #   + A H + +
    #   + + + + +
    #   + + + + +
    GRID = "+++I+|+HAL+|+AH++|+++++|+++++"
    SEP = "|"
    rows = solver.parse_grid(GRID, SEP)
    mo.md(
        f"""
        ### 1. Grid representation

        The string `{GRID}` with separator `{SEP!r}` parses into {len(rows)} rows:

        ```
        {chr(10).join(rows)}
        ```
        """
    )
    return GRID, SEP


@app.cell
def _(GRID, SEP, mo, solver):
    # Step 2: adjacent positions of a line = empty cells next to a tile.
    # In '++AB+C++' they are at index 1, 4 and 6 (0-indexed).
    line = "++AB+C++"
    spec_adj = solver.adjacent_positions(line)
    grid_rows = solver.parse_grid(GRID, SEP)
    row_adj = [solver.adjacent_positions(r) for r in grid_rows]
    mo.md(
        f"""
        ### 2. Adjacent positions

        `adjacent_positions("{line}")` -> `{spec_adj}`

        Adjacent positions of each row of the example board: `{row_adj}`
        (columns are handled the same way inside the solver).
        """
    )
    return


@app.cell
def _(mo, solver):
    # The sorted dictionary answers two dichotomic questions:
    # - "is this segment a substring of some word?" (suffix index, binary search)
    # - "which words start with this prefix?" (sorted words, binary search)
    seg_yes, seg_no = "HAL", "QZX"
    prefix_words = solver.words_with_prefix("TO")[:5]
    mo.md(
        f"""
        ### 3. Dichotomic dictionary lookups

        - `has_substring("{seg_yes}")` -> `{solver.has_substring(seg_yes)}`
        - `has_substring("{seg_no}")` -> `{solver.has_substring(seg_no)}`
        - `words_with_prefix("TO")` -> {len(solver.words_with_prefix("TO"))} words,
          e.g. `{prefix_words}` ...
        """
    )
    return


@app.cell
def _(GRID, SEP, mo, solver):
    # Step 3: one-letter placing investigation. For each cell, the letters that
    # can be placed there consistently in BOTH its row and its column.
    placements = solver.one_letter_placements(GRID, SEP, "LTO", 0)
    rendered = solver.render_placements(GRID, SEP, "LTO", 0)
    mo.md(
        f"""
        ### 4. One-letter placing investigation (rack `LTO`, 0 jokers)

        Cell `(r, c)` holds the placeable letters; `!` = adjacent but nothing
        placeable, `+` = not adjacent:

        ```
        {rendered}
        ```

        Raw placements grid: `{placements}`
        """
    )
    return


@app.cell
def _(GRID, SEP, mo, solver):
    # With a joker, ANY letter can be placed (it then becomes a fixed letter
    # scoring 0), so the placeable sets grow.
    rendered_joker = solver.render_placements(GRID, SEP, "", 1)
    mo.md(
        f"""
        ### 4b. Same investigation with 1 joker (empty rack)

        ```
        {rendered_joker}
        ```
        """
    )
    return


@app.cell
def _(GRID, SEP, mo, solver):
    # Steps 4-5: full resolution + scoring. Every playable word, best first.
    plays = solver.find_plays(GRID, SEP, "ILTO", 0)

    def play_rows(items, limit):
        return [
            {
                "word": p.word,
                "score": p.score,
                "at": f"({p.row},{p.col})",
                "dir": "H" if p.horizontal else "V",
                "jokers": p.joker_positions,
                "placed": p.placed,
            }
            for p in items[:limit]
        ]

    mo.md(f"### 5. Full resolution: {len(plays)} playable words (rack `ILTO`)")
    table = mo.ui.table(play_rows(plays, 15))
    table
    return (play_rows,)


@app.cell
def _(GRID, SEP, mo, play_rows, solver):
    # A joker play: TOTO down the right column, two letters from jokers.
    joker_plays = solver.find_plays(GRID, SEP, "TO", 2)
    mo.md("### 5b. With 2 jokers (rack `TO`)")
    mo.ui.table(play_rows(joker_plays, 10))
    return


@app.cell
def _(mo, play_rows, solver):
    # The same solver on a real 15x15 board (the `Board` model from the TUI),
    # serialized as a fixed-length string with '|' separators.
    from terminal_scrabble.grid import Board

    board = Board()
    for col, letter in zip((6, 7, 8), "HAL"):
        board.place(7, col, letter)
    flat = board.to_string()
    grid15 = "|".join(flat[i : i + 15] for i in range(0, len(flat), 15))
    plays15 = solver.find_plays(grid15, "|", "ILTO", 0)
    mo.md(
        f"""
        ### 6. 15x15 board with `HAL` at row 7

        {len(plays15)} playable words with rack `ILTO`:
        """
    )
    mo.ui.table(play_rows(plays15, 15))
    return grid15, plays15


@app.cell
def _(grid15, mo, plays15, solver):
    # Overlay the best play on the board.
    rows15 = solver.parse_grid(grid15, "|")
    best = plays15[0]
    cells = [list(r) for r in rows15]
    for r, c, ch in best.placed:
        cells[r][c] = ch.lower()  # new tiles in lowercase
    overlay = "\n".join(" ".join(row) for row in cells)
    mo.md(
        f"""
        ### 7. Best play: `{best.word}` (score {best.score}) at
        ({best.row},{best.col}) {'horizontal' if best.horizontal else 'vertical'}

        New tiles in lowercase:

        ```
        {overlay}
        ```
        """
    )
    return


if __name__ == "__main__":
    app.run()
