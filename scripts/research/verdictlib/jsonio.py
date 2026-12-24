"""Typed reading and writing of JSON: every value read is checked before it is used."""

import json
from collections.abc import Callable
from pathlib import Path
from typing import Final, TypeIs

# `json.loads` is typed as giving anything; as `object` every value has to be checked before use.
_LOADS: Final[Callable[[str], object]] = json.loads


class DataError(ValueError):
    """An input file or an answer is not what the protocol expects."""


def _is_dict(value: object) -> TypeIs[dict[str, object]]:
    return isinstance(value, dict)


def _is_list(value: object) -> TypeIs[list[object]]:
    return isinstance(value, list)


def loads(text: str) -> object:
    try:
        return _LOADS(text)
    except ValueError as error:
        msg = f"not JSON: {error}"
        raise DataError(msg) from error


def obj(value: object) -> dict[str, object]:
    if not _is_dict(value):
        msg = f"not an object: {value!r:.80}"
        raise DataError(msg)
    return value


def arr(value: object) -> list[object]:
    if not _is_list(value):
        msg = f"not a list: {value!r:.80}"
        raise DataError(msg)
    return value


def text(value: object) -> str:
    if not isinstance(value, str):
        msg = f"not a text: {value!r:.80}"
        raise DataError(msg)
    return value


def opt_text(value: object) -> str | None:
    return None if value is None else text(value)


def integer(value: object) -> int:
    if not isinstance(value, int) or isinstance(value, bool):
        msg = f"not a whole number: {value!r:.80}"
        raise DataError(msg)
    return value


def number(value: object) -> float:
    if not isinstance(value, int | float) or isinstance(value, bool):
        msg = f"not a number: {value!r:.80}"
        raise DataError(msg)
    return float(value)


def dumps(value: object) -> str:
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"), sort_keys=True)


def read(path: Path) -> object:
    return loads(path.read_text(encoding="utf-8"))


def write(path: Path, value: object) -> None:
    """Write through a temporary file, so a stopped run never leaves half a file behind."""
    path.parent.mkdir(parents=True, exist_ok=True)
    partial = path.with_name(path.name + ".part")
    _ = partial.write_text(dumps(value) + "\n", encoding="utf-8")
    _ = partial.replace(path)


def cached(path: Path, make: Callable[[], object]) -> object:
    """Read `path`, first making the value and saving it there when the file is not yet there.

    The value always comes from the file, so a fresh run and a resumed one see the same types.
    """
    if not path.exists():
        write(path, make())
    return read(path)
