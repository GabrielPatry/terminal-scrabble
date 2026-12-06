"""Type stubs for the Rust extension module."""

class ScoredWord:
    """A word with its Scrabble score and joker positions."""

    word: str
    score: int
    joker_positions: list[int]

    def __init__(self, word: str, score: int, joker_positions: list[int]) -> None: ...

class Play:
    """A word playable on the 2D board, with its score."""

    word: str
    score: int
    row: int
    col: int
    horizontal: bool
    joker_positions: list[int]
    placed: list[tuple[int, int, str]]

    def __init__(
        self,
        word: str,
        score: int,
        row: int,
        col: int,
        horizontal: bool,
        joker_positions: list[int],
        placed: list[tuple[int, int, str]],
    ) -> None: ...

class SolverDictionary:
    """Dictionary with the trie structures used by the 2D solver."""

    def __init__(self, dict_path: str) -> None: ...
    @property
    def words(self) -> list[str]: ...
    def find_words(self, letters: str) -> list[ScoredWord]: ...
    def find_radicals(self, letters: str, jokers: int) -> list[str]: ...
    def find_words_matching(
        self, radical: str, letters: str, jokers: int
    ) -> list[ScoredWord]: ...
    def is_word(self, word: str) -> bool: ...
    def has_prefix(self, prefix: str) -> bool: ...
    def has_prefix_matching(self, pattern: str) -> bool: ...
    @staticmethod
    def adjacent_positions(line: str) -> list[int]: ...
    @staticmethod
    def parse_grid(grid: str, separator: str) -> list[str]: ...
    def one_letter_placements(
        self, grid: str, separator: str, rack: str, jokers: int
    ) -> tuple[list[list[str]], list[list[str]]]: ...
    def render_placements(
        self, grid: str, separator: str, rack: str, jokers: int
    ) -> str: ...
    def find_plays(
        self, grid: str, separator: str, rack: str, jokers: int
    ) -> list[Play]: ...
