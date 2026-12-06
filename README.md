# Terminal Scrabble

A Scrabble solver with a Terminal User Interface designed with Textual, and a core solver written in Rust.

![Screenshot of the main window](Screenshots/Overview.png)

### Basic Setup and usage

There are currently no prebuilt wheel available, you need to build the project yourself to give it a try. This mean you should first clone the project :

```bash
git clone https://github.com/GabrielPatry/terminal-scrabble.git
```

Then building it. This requires :

- uv (to set up project environment and building pipeline)
- maturin (to build rust core)

If this requirement is satisfied, you should be able to run :

```bash
uv sync
```

It should fetch dependancies and build the rust core.

You can then download a dictionnary with .txt format here in the language you want : https://github.com/kamilmielnik/scrabble-dictionaries/tree/master

And put it in the root of the project with the name `dictionnary.txt`.

 The TUI can be then launched using :

```bash
uv run terminal-scrabble-tui
```

You can use `ctrl+V` to write vertically, and all you need is pressing `enter` in the letter picking area to update the top word list. Currently, only the top 50 scoring words are displayed.

This project can also be used as a CLI to find words for a given set of letters :

```bash
# Basic usage
uv run terminal-scrabble ABCDE

# Multiple jokers
uv run terminal-scrabble A**E
```

## Testing

Run the full verification loop:

```bash
uv sync && uv run ruff check . && uv run ty check . && uv run pytest
```

## Roadmap

Few features remain to implement before having a first complete version :

- reliable input checking 
- CLI with 2D grid
- Board bonuses
- track word played, and implement replay/unplay word
- shipping dictionnaries directly, and implementing a language selector
- prebuilt wheels
