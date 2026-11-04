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
        3. **one-letter placing investigation**: for each adjacent cell, which
           letters can be placed so that the segment through the cell is a
           dictionary word — checked in constant time on the **nested-map**
           dictionary. This yields TWO anchor grids: the *horizontal anchors*
           (row check, constraining vertical words) and the *vertical anchors*
           (column check, constraining horizontal words);
        4. **full resolution**: from each anchor, find every dictionary word
           that fits the free space given the rack (jokers allowed), every
           placed tile being validated by the anchor grid perpendicular to
           the word direction;
        5. **score** each play (main word + cross words, jokers score 0) and
           sort by score.

        The example uses the dictionary of `2D_SOLVER.md`
        (`ABAC, BAC, BADE, BEC, CAB, ABC, AA, AB`) and assumes an infinite
        supply of `A, B, C, D, E`.
        """
    )
    return (mo,)


@app.cell
def _(mo):
    from pathlib import Path

    from terminal_scrabble._rust import SolverDictionary

    try:
        here = Path(__file__).resolve().parent
    except NameError:
        here = Path.cwd()

    def find(name: str) -> Path | None:
        for candidate in (here / name, here.parent / name, Path.cwd() / name):
            if candidate.exists():
                return candidate
        return None

    spec_dict = find("test_dictionnary.txt")
    assert spec_dict is not None, "test_dictionnary.txt not found"
    solver = SolverDictionary(str(spec_dict))
    real_dict = find("dictionnary.txt")
    real_solver = SolverDictionary(str(real_dict)) if real_dict else None
    note = (
        f"`dictionnary.txt` found at `{real_dict}` — used for the final demo."
        if real_dict
        else "`dictionnary.txt` not found — the final real-board demo is skipped."
    )
    mo.md(
        f"""
        Loaded the **{len(solver.words)}** words of the `2D_SOLVER.md`
        dictionary: {", ".join(solver.words)}.

        {note}
        """
    )
    return real_dict, real_solver, solver


@app.cell
def _(GRID, SEP, mo, solver):
    # Step 1: the grid as a fixed-length string, lines joined by a separator.
    # The 5x5 example board of 2D_SOLVER.md ('+' = no letter):
    #   + + + A +
    #   + A B A C
    #   + A A + +
    #   + + C + +
    #   + + + + +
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


@app.cell
def _():
    # Step 2: adjacent positions of a line = empty cells next to a tile.
    GRID = "+++A+|+ABAC|+AA++|++C++|+++++"
    SEP = "|"
    return GRID, SEP


@app.cell
def _(GRID, SEP, mo, solver):
    # In '++AB+C++' the adjacent positions are at index 1, 4 and 6 (0-indexed).
    line = "++AB+C++"
    spec_adj = solver.adjacent_positions(line)
    row_adj = [solver.adjacent_positions(r) for r in solver.parse_grid(GRID, SEP)]
    mo.md(
        f"""
        ### 2. Adjacent positions

        `adjacent_positions("{line}")` -> `{spec_adj}`

        Adjacent positions of each row of the example board: `{row_adj}`
        (columns are handled the same way inside the solver).
        """
    )


@app.cell
def _(mo, solver):
    # Step 3: the nested-map dictionary. 'ABAC' exists because the walk
    # full_map['A']['B']['A']['C'] ends on a word node; 'ABB' dies on the
    # missing child full_map['A']['B']['B'] (the null of the spec).
    checks = ["ABAC", "ABB", "AC", "ABACC"]
    lookups = {w: solver.is_word(w) for w in checks}
    mo.md(
        f"""
        ### 3. Nested-map dictionary lookups

        `is_word` walks one map level per letter:

        {chr(10).join(f'- `is_word("{w}")` -> `{v}`' for w, v in lookups.items())}

        `words_with_prefix("AB")` -> `{solver.words_with_prefix("AB")}`
        (dichotomic search on the sorted words)
        """
    )


@app.cell
def _(GRID, SEP, mo, solver):
    # Step 4: one-letter placing investigation. For each adjacent cell, the
    # letters whose segment through the cell is a word, checked per line and
    # per column: this gives the two anchor grids of 2D_SOLVER.md.
    horizontal, vertical = solver.one_letter_placements(GRID, SEP, "ABCDE", 0)
    rendered = solver.render_placements(GRID, SEP, "ABCDE", 0)
    mo.md(
        f"""
        ### 4. One-letter placing investigation (rack `ABCDE`, 0 jokers)

        `one_letter_placements` returns the two anchor grids — the
        **horizontal anchors** (row check, to form vertical words) and the
        **vertical anchors** (column check, to form horizontal words):

        ```
        {rendered}
        ```

        Raw horizontal grid: `{horizontal}`

        Raw vertical grid: `{vertical}`
        """
    )


@app.cell
def _(GRID, SEP, mo, solver):
    # With a joker, ANY letter can be placed during the investigation (it
    # then becomes a fixed letter scoring 0), so the placeable sets grow.
    rendered_joker = solver.render_placements(GRID, SEP, "", 1)
    mo.md(
        f"""
        ### 4b. Same investigation with 1 joker (empty rack)

        ```
        {rendered_joker}
        ```
        """
    )


@app.cell
def _(mo):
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

    return (play_rows,)


@app.cell
def _(GRID, SEP, mo, play_rows, solver):
    # Steps 5: full resolution. The anchors leave two options: 'A' at (0, 2),
    # or 'A'/'B' at (0, 4). At (0, 4) no word fits 'AC+++' or 'BC+++', and
    # 'AC'/'BC' are not words, so nothing can be played there. At (0, 2) the
    # only move is placing 'A' alone, forming AA across and ABAC down.
    plays = solver.find_plays(GRID, SEP, "ABCDE", 0)
    mo.md(
        f"""
        ### 5. Full resolution: {len(plays)} playable words (rack `ABCDE`)

        Both plays place the same single `A` at (0, 2) and score
        `AA + ABAC = 2 + 8 = 10` (main word + cross word).
        """
    )
    mo.ui.table(play_rows(plays, 15))
    return (plays,)


@app.cell
def _(GRID, SEP, mo, play_rows, solver):
    # The same move with a joker from an empty rack: the joker scores 0.
    joker_plays = solver.find_plays(GRID, SEP, "", 1)
    mo.md(
        """
        ### 5b. With 1 joker (empty rack)

        The `A` at (0, 2) is played as a joker: it scores 0 in the main word
        and in the cross word, so both plays lose one point.
        """
    )
    mo.ui.table(play_rows(joker_plays, 10))


@app.cell
def _(mo, real_dict, real_solver):
    # The real French dictionary, when present, for the 15x15 demo.
    if real_solver is None:
        mo.md(
            """
            ### 6. Real 15x15 board

            `dictionnary.txt` not found — skipped (see the note at the top).
            """
        )
    else:
        mo.md(
            f"""
            ### 6. Real 15x15 board

            Loaded **{len(real_solver.words):,}** words from `{real_dict.name}`.
            """
        )


@app.cell
def _(mo, play_rows, real_solver):
    # The same solver on a real 15x15 board (the `Board` model from the TUI),
    # serialized as a fixed-length string with '|' separators.
    if real_solver is None:
        grid15 = None
        plays15 = []
        mo.md("Skipped: no real dictionary.")
    else:
        from terminal_scrabble.grid import Board

        board = Board()
        for col, letter in zip((6, 7, 8), "HAL"):
            board.place(7, col, letter)
        flat = board.to_string()
        grid15 = "|".join(flat[i : i + 15] for i in range(0, len(flat), 15))
        plays15 = real_solver.find_plays(grid15, "|", "ILTO", 0)
        mo.md(f"{len(plays15)} playable words with rack `ILTO`:")
        mo.ui.table(play_rows(plays15, 15))
    return grid15, plays15


@app.cell
def _(grid15, mo, plays15, real_solver):
    # Overlay the best play on the board.
    if real_solver is None or not plays15:
        mo.md("Skipped: no plays to overlay.")
    else:
        rows15 = real_solver.parse_grid(grid15, "|")
        best = plays15[0]
        cells = [list(r) for r in rows15]
        for r, c, ch in best.placed:
            cells[r][c] = ch.lower()  # new tiles in lowercase
        overlay = "\n".join(" ".join(row) for row in cells)
        mo.md(
            f"""
            ### 7. Best play: `{best.word}` (score {best.score}) at
            ({best.row},{best.col}) {"horizontal" if best.horizontal else "vertical"}

            New tiles in lowercase:

            ```
            {overlay}
            ```
            """
        )


if __name__ == "__main__":
    app.run()
