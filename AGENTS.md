# Agent Development Guidelines

This document defines coding standards and expectations for AI agents working on this project.

## General

Update the README when you add functionalities, and make sure the procedure to build the project is clearly explained in the README.

## Commands

All commands must go through `uv`. Do not call `pip`, `python`, `pytest`, `ruff`, `ty`, or `maturin` directly.

### Allowed commands

| Action | Command |
|--------|---------|
| Install / sync dependencies | `uv sync` |
| Run the CLI | `uv run terminal-scrabble <letters>` |
| Run the CLI as a module | `uv run terminal_scrabble.cli <letters>` |
| Lint | `uv run ruff check .` |
| Format | `uv run ruff format .` |
| Type check | `uv run ty check .` |
| Run Python tests | `uv run pytest` |
| Run Rust tests | `uv run --no-project cargo test` |

### Verification loop

Before considering any task complete, run the full verification loop:

```bash
uv sync && uv run ruff check . && uv run ty check . && uv run pytest && uv run --no-project cargo test
```

All checks must pass. Do not skip any step.

## Python

### Testing
- **Framework**: Use `pytest` for all unit tests
- **Coverage**: Every function must have corresponding tests
- **Scope**: Tests should cover the majority of the codebase

### Code Quality
- **Function Length**: Keep all functions under 15 lines
- **Type Safety**: Use `ty` for type checking; all elements must be explicitly typed for readability and safety
- **Formatting**: Use `ruff` for code formatting
- **Error Handling**: All exceptions must be properly handled

### Environment
- The Rust code should have zero dependencies beyond `pyo3`

### Organization
- Use appropriate file separation to organize code logically
- Use classes where appropriate to group related functionality
- Python source lives in `python/terminal_scrabble/`
- Tests live in `tests/`

## Rust

### Testing
- **Requirement**: Write unit tests for every function including Rust functions
- **Running them**: Rust unit tests (the `#[cfg(test)]` modules in `src/`) are run with `uv run --no-project cargo test`; they are not covered by `pytest` and must be part of the verification loop above

### Code Quality
- Use proper organization with file separation
- Use structs appropriately to model data structures
- Rust source lives in `src/` with `Cargo.toml` at the project root
