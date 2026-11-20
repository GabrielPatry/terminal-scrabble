# Terminal Scrabble

A CLI word finder for Scrabble with Rust-accelerated matching.

## Features

- Find all possible words from a set of letters
- Support for jokers/wildcards (`*`)
- Words sorted by Scrabble score (descending)
- 2D board solver with the premium squares of the standard 15x15 board
  (double/triple letter, double/triple word)
- Fast matching using Rust

## Installation

### Prerequisites

- Python 3.13+
- Rust toolchain (cargo, rustc)
- [uv](https://docs.astral.sh/uv/) — handles everything else, including building the Rust extension via maturin (build isolation)

### Build

```bash
uv sync
```

This installs all dependencies and builds the Rust extension automatically. No manual `maturin` or `pip` step is needed.

## Usage

```bash
# Basic usage
uv run terminal-scrabble ABCDE

# With a joker (wildcard)
uv run terminal-scrabble ABC*

# Multiple jokers
uv run terminal-scrabble A**E

# Terminal UI (TUI)
uv run terminal-scrabble-tui
```

### Terminal UI

The project also ships a dedicated terminal user interface built with
[Textual](https://textual.textualize.io/), launched with the
`terminal-scrabble-tui` command. The TUI is a full Scrabble solver:

- Type letters to place tiles on the 15x15 board; arrows or clicks move
  the cursor. `ctrl+v` toggles the direction mode, shown in the sidebar status
  line (`horizontal` or `vertical`):
  in horizontal mode typing advances right and `backspace` steps left to
  remove the previous tile; in vertical mode typing advances down and
  `backspace` steps up. The letter case never affects the direction.
- Enter your rack in the sidebar input (`ABC`, `AB*` with jokers) and press
  `enter`: the Rust 2D solver plays every legal word on the current board,
  best score first. The rack stays visible after solving: its border is
  green while the rack and board still match the last resolution, and
  turns orange as soon as either changes.
- At most the 50 best plays are listed (the status line reports the total);
  highlight a suggestion to preview the word at its board position — only
  the letters the play would add are highlighted in green, letters already
  on the board keep their look (jokers are shown as `*`); press `ctrl+s` to
  hide or show the sidebar.
- The premium squares of the standard 15x15 board are shown on the grid as
  small muted labels (`2L`, `3L`, `2W`, `3W`) on subtly tinted cells; the
  label is replaced by the letter while a tile sits on the cell. Scores in
  the suggestions already include these bonuses.

The TUI loads `dictionnary.txt` from the working directory (the same file
the CLI uses); the sidebar shows a status message when it cannot be found.

### Letter Values

Letters have the following Scrabble values:
- 1 point: A, E, I, O, U, L, N, S, T, R
- 2 points: D, G
- 3 points: B, C, M, P
- 4 points: F, H, V, W, Y
- 5 points: K
- 8 points: J, X
- 10 points: Q, Z
- 0 points: * (joker/wildcard)

### Output Format

The output shows:
- Rank (1, 2, 3, ...)
- The actual word (as it appears in the dictionary)
- Score (sum of letter values, jokers contribute 0)
- Joker positions (0-indexed) when jokers are used

Example output:
```
Found 19 possible words for letters: ABCDE
==================================================
   1. BAC                       Score:   7
   2. BADE                      Score:   7
   3. BEC                       Score:   7
   ...
```

With jokers:
```
Found 63 possible words for letters: ABC*
==================================================
   1. ABAC                      Score:   7  (jokers at: 0)
   2. BAC                       Score:   7
   3. BACS                     Score:   7  (jokers at: 3)
   ...
```

## Project Structure

```
terminal-scrabble/
├── Cargo.toml                  # Rust crate manifest
├── Cargo.lock                  # Rust dependency lock
├── src/
│   └── lib.rs                  # Rust source (pyo3 extension)
├── python/
│   └── terminal_scrabble/
│       ├── __init__.py         # Package init
│       ├── cli.py              # CLI interface
│       ├── _rust.pyi           # Type stubs for the Rust extension
│       └── py.typed            # PEP 561 marker
├── tests/
│   └── test_basic.py           # Pytest test suite
├── test_dictionnary.txt        # Small dictionary dedicated to tests
├── dictionnary.txt             # French dictionary (411,429 words, not committed)
├── pyproject.toml              # Project & build configuration
└── uv.lock                     # uv dependency lock
```

## Implementation Details

### Rust Library

The Rust extension (`terminal_scrabble._rust`) exposes a single
`SolverDictionary` class, backed by the nested-map (trie) structure of
`2D_SOLVER.md`:

1. **Loading**: validates dictionary files (alphabetic lines only,
   uppercased, deduplicated)
2. **`find_words(letters)`**: the rack-only search — a depth-first walk of
   the trie with the available letters, `'*'` jokers filling the missing
   ones (each word found once, with as few jokers as possible), scored and
   sorted best first
3. **`find_radicals(letters, jokers)`**: every sequence buildable from the
   letters that at least one word starts with
4. **`find_words_matching(radical, letters, jokers)`**: all the words having
   a given radical — a board window with letters at their index, `'+'`
   free slots and `'*'` wildcard tiles
5. **`find_plays(grid, ...)`**: the 2D board solver (next section)

### 2D Board Solver

`SolverDictionary` also solves the real 2D board, not just the rack.
The algorithm is the classic move generator of Appel & Jacobson
("The world's fastest Scrabble program", CACM 31(5), 1988), described in
`2D_SOLVER.md`:

1. the board is a fixed-length string, lines joined by a separator char
   (`'+'` = no letter, `'*'` = wildcard tile already on the board);
2. **cross-checks**: for each empty cell, the letters forming a dictionary
   word in the segment through the cell — checked in constant time on the
   **nested-map** (trie) dictionary structure, stored as one bitmask per
   cell and per direction. This yields the two anchor grids of
   `2D_SOLVER.md`: the *horizontal anchors* (row check, constraining
   vertical words) and the *vertical anchors* (column check, constraining
   horizontal words);
3. **anchors**: the empty cells adjacent to a tile — every legal move
   covers at least one of them (the first move covers the center cell);
4. **full resolution**: for each anchor, the *left parts* (the contiguous
   run of tiles to its left, or rack prefixes on the non-anchor squares
   left of it) are **extended rightwards** by a pruned walk of the trie —
   board tiles are consumed as is, rack tiles are placed within their
   cross-check set, and every whole word reached is a legal move, found
   exactly once. The dictionary is never scanned word by word;
5. plays are scored (main word + cross words, jokers score 0) and sorted
   by score. On the standard 15x15 board the premium squares apply: a
   letter bonus doubles/triples the tile newly placed on it, a word bonus
   doubles/triples the whole word covering it (several word bonuses
   stack), and a premium never counts for a tile already on the board.
   Boards of any other size score plain letter values.

```python
from terminal_scrabble._rust import SolverDictionary

solver = SolverDictionary("dictionnary.txt")
# board as a fixed-length string, '|' between lines
plays = solver.find_plays("+++I+|+HAL+|+AH++|+++++|+++++", "|", "ILTO", 0)
for p in plays:
    print(p.word, p.score, (p.row, p.col), "H" if p.horizontal else "V")
```

A marimo notebook walking through the algorithm with the example of
`2D_SOLVER.md` lives in `notebooks/2d_solver.py`:

```bash
uv run marimo edit notebooks/2d_solver.py
```

### Python CLI

The Python CLI provides a simple command-line interface:
- Accepts letters as command-line argument
- Displays results sorted by score
- Shows the actual word with joker positions listed separately

## Testing

Run the full verification loop:

```bash
uv sync && uv run ruff check . && uv run ty check . && uv run pytest
```

The tests run against the small `test_dictionnary.txt` at the repository root
(the example dictionary of `2D_SOLVER.md`), so no large dictionary file is
needed. Rust unit tests run with `cargo test`.

Or test the library directly:

```python
from terminal_scrabble._rust import SolverDictionary

d = SolverDictionary("dictionnary.txt")
results = d.find_words("ABCDE")

for r in results:
    print(f"{r.word} - {r.score} - jokers: {r.joker_positions}")
```

## Performance

The dictionary contains 411,429 words. Every search walks the nested-map
structure only where the dictionary actually continues, so the whole
dictionary is never scanned linearly:
- `find_words` visits only the trie nodes reachable from the rack letters
- `find_plays` walks the trie only from the anchors of each line, pruned
  by the cross-check bitmasks and the rack — an empty or single-word 15x15
  board resolves in a fraction of a second
