# Terminal Scrabble

A CLI word finder for Scrabble with Rust-accelerated matching.

## Features

- Find all possible words from a set of letters
- Support for jokers/wildcards (`*`)
- Words sorted by Scrabble score (descending)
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
```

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
├── dictionnary.txt             # French dictionary (411,429 words)
├── pyproject.toml              # Project & build configuration
└── uv.lock                     # uv dependency lock
```

## Implementation Details

### Rust Library

The Rust extension (`terminal_scrabble._rust`) provides:

1. **Dictionary**: Loads and validates dictionary files
   - Checks that each line contains only alphabetic characters
   - Converts words to uppercase
   - Stores words in memory

2. **Word Matching**: Efficient algorithm to find valid words
   - Sorts letters in each word
   - Uses two-pointer technique to match against input letters
   - Handles jokers by allowing "skips" when checking
   - Tracks joker positions for output display

3. **Scoring**: Calculates word scores based on letter values

### 2D Board Solver

`SolverDictionary` (Rust, described in `2D_SOLVER.md`) solves the real 2D
board, not just the rack. The algorithm follows the steps of `2D_SOLVER.md`:

1. the board is a fixed-length string, lines joined by a separator char
   (`'+'` = no letter, `'*'` = wildcard tile already on the board);
2. for each row and column, the empty cells adjacent to a tile are found;
3. **one-letter placing investigation**: for each adjacent cell, the letters
   whose segment through the cell is a dictionary word — checked in
   constant time on the **nested-map** (trie) dictionary structure. This
   yields two anchor grids: the *horizontal anchors* (row check, constraining
   vertical words) and the *vertical anchors* (column check, constraining
   horizontal words);
4. **full resolution**: from each anchor, every dictionary word fitting the
   free space is tried against the rack (jokers allowed), each placed tile
   being validated by the anchor grid perpendicular to the word direction;
5. plays are scored (main word + cross words, jokers score 0) and sorted
   by score.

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
from terminal_scrabble._rust import Dictionary

d = Dictionary("dictionnary.txt")
results = d.find_words("ABCDE")

for r in results:
    print(f"{r.word} - {r.score} - jokers: {r.joker_positions}")
```

## Performance

The dictionary contains 411,429 words. The matching algorithm is optimized with:
- Early length checks to skip impossible words
- Sorted letters for efficient comparison
- Two-pointer technique for O(n) matching per word

On a typical system, finding words for 7 letters takes approximately 1-2 seconds.
