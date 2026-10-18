"""Type stubs for the Rust extension module."""

class ScoredWord:
    """A word with its Scrabble score and joker positions."""

    word: str
    score: int
    joker_positions: list[int]

    def __init__(self, word: str, score: int, joker_positions: list[int]) -> None: ...

class Dictionary:
    """Dictionary for word matching."""

    def __init__(self, dict_path: str) -> None: ...

    @property
    def words(self) -> list[str]: ...

    def find_words(self, letters: str) -> list[ScoredWord]: ...
