"""Command-line interface for terminal-scrabble."""

import os
import sys

from terminal_scrabble._rust import SolverDictionary


def get_dict_path() -> str:
    """Get the path to the dictionary file."""
    possible_paths = [
        "dictionnary.txt",  # we will consider this aspect later
    ]

    for path in possible_paths:
        if os.path.exists(path):
            return path

    return "dictionnary.txt"  # Default


def format_joker_info(joker_positions: list[int]) -> str:
    """Format joker positions for display."""
    if not joker_positions:
        return ""
    positions = ", ".join(str(p) for p in joker_positions)
    return f"  (jokers at: {positions})"


def main() -> None:
    """Main CLI entry point."""
    if len(sys.argv) < 2:
        print("Usage: terminal-scrabble <letters>")
        print("  Example: terminal-scrabble ABCDE")
        print("  Example: terminal-scrabble ABC* (where * is a joker/wildcard)")
        sys.exit(1)

    letters = sys.argv[1].upper()

    dict_path = get_dict_path()

    try:
        dictionary = SolverDictionary(dict_path)
    except ValueError as e:
        print(f"Error loading dictionary: {e}")
        sys.exit(1)

    results = dictionary.find_words(letters)

    print(f"\nFound {len(results)} possible words for letters: {letters}")
    print("=" * 50)

    for i, scored_word in enumerate(results, 1):
        joker_info = format_joker_info(scored_word.joker_positions)
        print(f"{i:4}. {scored_word.word:25} Score: {scored_word.score:3}{joker_info}")


if __name__ == "__main__":
    main()
