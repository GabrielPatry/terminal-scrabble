# Terminal Scrabble

A Scrabble solver with a terminal user interface designed with [Textual](https://textual.textualize.io/), and a core solver written in [Rust](https://www.rust-lang.org/), exposed to Python through [PyO3](https://pyo3.rs/).

![Screenshot of the main window](Screenshots/Overview.png)

### Basic setup and usage

There are currently no prebuilt wheels available, so you need to build the project yourself to give it a try. This means you should first clone the project:

```bash
git clone https://github.com/GabrielPatry/terminal-scrabble.git
```

Then, build it. This requires:

- [uv](https://docs.astral.sh/uv/) — to set up the project environment and run the build pipeline
- a [Rust toolchain](https://www.rust-lang.org/tools/install) — needed to compile the Rust core with [maturin](https://www.maturin.rs/), the build backend (maturin is fetched automatically by `uv sync` in an isolated build environment, so you don't need to install it yourself)

If these requirements are met, you should be able to run:

```bash
uv sync
```

It should fetch the dependencies and build the Rust core.

You can then download a dictionary in `.txt` format for the language you want: https://github.com/kamilmielnik/scrabble-dictionaries/tree/master

And put it in the root of the project with the name `dictionnary.txt`.

The TUI can then be launched using:

```bash
uv run terminal-scrabble-tui
```

You can use `ctrl+V` to write vertically, and all you need is pressing `enter` in the letter input to update the top word list. Currently, only the top 50 scoring words are displayed.

This project can also be used as a CLI to find words for a given set of letters:

```bash
# Basic usage
uv run terminal-scrabble ABCDE

# Multiple jokers
uv run terminal-scrabble A**E
```

## Testing

Run the full verification loop:

```bash
uv sync && uv run ruff check . && uv run ty check . && uv run pytest && uv run --no-project cargo test
```

This covers both the Python tests (`pytest`, in `tests/`) and the Rust unit tests (`cargo test`, the `#[cfg(test)]` modules in `src/`). To run only one side:

```bash
uv run pytest                      # Python tests only
uv run --no-project cargo test      # Rust tests only
```

## Roadmap

A few features remain before a first complete version:

- reliable input checking
- CLI with 2D grid
- board bonuses
- track words played, and implement replay/unplay word
- ship dictionaries directly, and implement a language selector
- prebuilt wheels
- allow to load more that 50 words from the TUI
