import marimo

__generated_with = "0.25.2"
app = marimo.App(width="medium")


@app.cell
def _():
    import marimo as mo

    mo.md(
        """
        # 2D Scrabble solver

        Showcase of the Rust module `terminal_scrabble._rust.SolverDictionary`,
        implementing `2D_SOLVER.md` on its own example — the dictionary
        `ABAC, BAC, BADE, BEC, CAB, ABC, AA, AB`, an infinite supply of
        `A, B, C, D, E`, and this 5x5 board:

        ```
        + + + A +
        + A B A C
        + A A + +
        + + C + +
        + + + + +
        ```

        The steps:

        1. **grid** — the board is a fixed-length string, lines joined by a
           separator char (`'+'` = no letter);
        2. **dictionary** — a nested-map structure: a non-null walk is a
           *prefix* match, and a word exists when the walk ends on the
           end-of-sequence entry `'#'` (see the corrected `2D_SOLVER.md`);
        3. **one-letter placing investigation** — for each empty cell adjacent
           to a tile, the letters making a word in the segment through the
           cell. This yields two anchor grids: *horizontal anchors* (row
           check, constraining vertical words) and *vertical anchors*
           (column check, constraining horizontal words);
        4. **full resolution** — from each anchor, every word fitting the free
           space given the rack, each placed tile validated by the anchor
           grid perpendicular to the word direction;
        5. **score** — main word + cross words, jokers score 0.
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
        f"`dictionnary.txt` found — the last cell runs the {len(real_solver.words):,}"
        " words of the real dictionary on a 15x15 board."
        if real_solver
        else "`dictionnary.txt` not found — the last cell is skipped."
    )
    mo.md(
        f"""
        ### 1. The dictionary

        `SolverDictionary(path)` loads and validates a word list. Its `words`
        attribute holds the sorted dictionary — here the {len(solver.words)}
        words of `2D_SOLVER.md`: {", ".join(solver.words)}.

        {note}
        """
    )
    return real_solver, solver


@app.cell
def _(mo, solver):
    # The nested-map structure distinguishes prefixes from words: a non-null
    # walk only means some word starts with the sequence; the word itself
    # exists when the walk ends on the end-of-sequence entry '#'.
    checks = ["", "A", "AB", "ABA", "ABAC", "ABACC", "ABB", "D"]
    lookup_rows = [
        {
            "sequence": repr(seq),
            "is_word": solver.is_word(seq),
            "has_prefix": solver.has_prefix(seq),
        }
        for seq in checks
    ]
    mo.md(
        """
        ### 2. Prefixes vs words

        `has_prefix(seq)` walks `full_map[seq[0]][seq[1]]...` and only checks
        no entry is null; `is_word(seq)` continues to the `'#'` entry. So
        `full_map['A']['B']` is non-null (ABAC, ABC start with AB), but `AB`
        is a word only because `full_map['A']['B']['#']` exists — while
        `ABA` is a mere prefix of `ABAC`.
        """
    )
    mo.ui.table(lookup_rows, selection=None)


@app.cell
def _(mo, real_dict, real_solver, solver):
    # The rack-only search shares the nested-map dictionary with the board
    # solver: find_words walks the trie with the available letters, using
    # jokers ('*') for the missing ones. Demonstrated on the full dictionary
    # when present, else on the test dictionary.
    demo = real_solver if real_solver is not None else solver
    source = real_dict.name if real_solver is not None else "test_dictionnary.txt"
    letters = "ABCDE" if real_solver is not None else "ABC*"
    found = demo.find_words(letters)
    top = [
        {"word": r.word, "score": r.score, "jokers": r.joker_positions}
        for r in found[:15]
    ]
    mo.md(
        f"""
        ### 3. Simple word search

        `find_words("{letters}")` on `{source}`: **{len(found)}** words
        formable, best score first (top 15 shown). Each result is a
        `ScoredWord` exposing `word`, `score` and `joker_positions`.
        """
    )
    mo.ui.table(top, selection=None)


@app.cell
def _(mo, solver):
    # The building blocks of the full resolution, both answered by one walk
    # of the nested map: the radicals buildable from the rack, and the words
    # having a given radical (a board window: letters at their index,
    # '+' = free slot, '*' = wildcard tile).
    radicals = solver.find_radicals("ABCDE", 0)
    window = "+BAC"
    matching = solver.find_words_matching(window, "ABCDE", 0)
    mo.md(
        f"""
        ### 4. Radicals and board windows

        `find_radicals("ABCDE", 0)` -> **{len(radicals)}** radicals:
        `{", ".join(radicals)}`

        `find_words_matching("{window}", "ABCDE", 0)` -> the words having
        the board window `{window}` as fixed letters, the free slot `'+'`
        filled from the rack: `{[r.word for r in matching]}`.

        `find_plays` groups these queries: one walk of the nested map per
        line start resolves the whole board, instead of restarting a word
        search at every position.
        """
    )


@app.cell
def _():
    # Step 3: the board as a fixed-length string, lines joined by '|'.
    GRID = "+++A+|+ABAC|+AA++|++C++|+++++"
    SEP = "|"
    return GRID, SEP


@app.cell
def _(GRID, SEP, mo, solver):
    # parse_grid splits the fixed-length string back into its rows.
    rows = solver.parse_grid(GRID, SEP)
    mo.md(
        f"""
        ### 5. The board

        `{GRID}` with separator `{SEP!r}` parses into {len(rows)} rows:

        ```
        {chr(10).join(rows)}
        ```
        """
    )


@app.cell
def _(mo, solver):
    # Step 4: adjacent positions of a line = empty cells next to a tile.
    # In '++AB+C++' they are at index 1, 4 and 6 (0-indexed).
    line = "++AB+C++"
    spec_adj = solver.adjacent_positions(line)
    mo.md(
        f"""
        ### 6. Adjacent positions

        `adjacent_positions("{line}")` -> `{spec_adj}`

        Rows and columns are handled the same way inside the solver.
        """
    )


@app.cell
def _(GRID, SEP, mo, solver):
    # The one-letter placing investigation: for each adjacent cell, the
    # letters whose segment through the cell is a word, checked per row and
    # per column. render_placements shows the two anchor grids;
    # one_letter_placements returns them as the raw (horizontal, vertical)
    # pair of placeable-letter grids.
    rendered = solver.render_placements(GRID, SEP, "ABCDE", 0)
    mo.md(
        f"""
        ### 7. One-letter placing investigation (rack `ABCDE`, 0 jokers)

        ```
        {rendered}
        ```

        `(A)` = only `A` is placeable, `(A|B)` = `A` or `B`, `!` = adjacent
        but nothing is placeable, `+` = not adjacent in this direction.
        """
    )


@app.cell
def _(mo, solver):
    def play_rows(items):
        return [
            {
                "word": p.word,
                "score": p.score,
                "at": f"({p.row},{p.col})",
                "dir": "H" if p.horizontal else "V",
                "jokers": p.joker_positions,
                "placed": p.placed,
            }
            for p in items
        ]

    return (play_rows,)


@app.cell
def _(GRID, SEP, mo, play_rows, solver):
    # Full resolution. The anchors leave two options: 'A' at (0, 2), or
    # 'A'/'B' at (0, 4). No word fits 'AC+++' or 'BC+++', and 'AC'/'BC' are
    # not words, so nothing can be played at (0, 4). The only move is placing
    # 'A' alone at (0, 2), forming AA across and ABAC down.
    plays = solver.find_plays(GRID, SEP, "ABCDE", 0)
    mo.md(
        f"""
        ### 8. Full resolution: {len(plays)} plays (rack `ABCDE`)

        Both plays place the same single `A` at (0, 2) and score
        `AA + ABAC = 2 + 8 = 10` (main word + cross word). Each `Play` exposes
        `word`, `score`, `row`, `col`, `horizontal`, `joker_positions` and
        the placed tiles.
        """
    )
    mo.ui.table(play_rows(plays), selection=None)


@app.cell
def _(GRID, SEP, mo, play_rows, solver):
    # The same move with a joker from an empty rack: the joker behaves like
    # any letter during the investigation, then scores 0 once placed.
    joker_plays = solver.find_plays(GRID, SEP, "", 1)
    mo.md(
        """
        ### 9. With 1 joker (empty rack)

        The `A` at (0, 2) is played as a joker: it scores 0 in the main word
        and in the cross word, so both plays lose one point.
        """
    )
    mo.ui.table(play_rows(joker_plays), selection=None)


@app.cell
def _(mo, play_rows, real_dict, real_solver):
    # The same solver on a real 15x15 board (the `Board` model from the TUI),
    # serialized as a fixed-length string with '|' separators.
    if real_solver is None:
        mo.md("### 10. Real 15x15 board\n\nSkipped: `dictionnary.txt` not found.")
    else:
        from terminal_scrabble.grid import Board

        board = Board()
        for col, letter in zip((6, 7, 8), "HAL"):
            board.place(7, col, letter)
        flat = board.to_string()
        grid15 = "|".join(flat[i : i + 15] for i in range(0, len(flat), 15))
        plays15 = real_solver.find_plays(grid15, "|", "ILTO", 0)
        if not plays15:
            mo.md(
                f"""
                ### 10. Real 15x15 board

                `HAL` at row 7, rack `ILTO`: no playable word in
                `{real_dict.name}`.
                """
            )
        else:
            best = plays15[0]
            cells = [list(r) for r in real_solver.parse_grid(grid15, "|")]
            for r, c, ch in best.placed:
                cells[r][c] = ch.lower()  # new tiles in lowercase
            overlay = "\n".join(" ".join(row) for row in cells)
            mo.md(
                f"""
                ### 10. Real 15x15 board

                `HAL` at row 7, rack `ILTO`: {len(plays15)} plays. Best play:
                `{best.word}` (score {best.score}) at ({best.row},{best.col})
                {"horizontal" if best.horizontal else "vertical"}, new tiles
                in lowercase:

                ```
                {overlay}
                ```
                """
            )
            mo.ui.table(play_rows(plays15[:15]), selection=None)


if __name__ == "__main__":
    app.run()
