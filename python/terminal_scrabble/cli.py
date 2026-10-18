"""Command-line interface for terminal-scrabble."""

import os
import sys

from terminal_scrabble._rust import Dictionary


def get_dict_path() -> str:
    """Get the path to the dictionary file."""
    possible_paths = [
        "dictionnary.txt",  # we will consider this aspect later
    ]

    for path in possible_paths:
        if os.path.exists(path):
            return path

    return "dictionnary.txt"  # Default


def format_word_with_jokers(word: str, joker_positions: list[int]) -> str:
    """Format a word with '*' inserted at joker positions."""
    if not joker_positions:
        return word

    word_list = list(word)
    for pos in joker_positions:
        if pos < len(word_list):
            word_list[pos] = '*'

    return ''.join(word_list)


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
        dictionary = Dictionary(dict_path)
    except ValueError as e:
        print(f"Error loading dictionary: {e}")
        sys.exit(1)

    results = dictionary.find_words(letters)

    print(f"\nFound {len(results)} possible words for letters: {letters}")
    print("=" * 50)

    for i, scored_word in enumerate(results, 1):
        word_with_jokers = format_word_with_jokers(
            scored_word.word, scored_word.joker_positions
        )
        print(f"{i:4}. {word_with_jokers:25} Score: {scored_word.score:3}")


if __name__ == "__main__":
    main()
