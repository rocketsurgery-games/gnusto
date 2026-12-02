"""The Grue map value (docs/grue-semantics.md section 5).

An immutable, insertion-ordered mapping from any Grue value to any Grue value.
Keys are compared with Grue's own ``=`` (``values_equal``): ``1`` and ``true``
are different keys, a string key never matches a keyword key. Re-associating an
existing key keeps its position; equality ignores order.

Every "update" returns a new map. The class is deliberately small: it is the
reference for the Rust port's map, so it implements only what the spec names.
"""

from __future__ import annotations

from typing import Any, Iterable, Iterator

from .values import values_equal


def _key_id(k: Any) -> tuple:
    """A hashable identity for a key that agrees with ``values_equal``."""
    from .values import type_name

    t = type_name(k)
    if t in ("nil", "boolean", "integer", "string", "entity"):
        return (t, k)
    if t in ("keyword", "symbol"):
        return (t, k.name)
    if t == "list":
        return (t, tuple(_key_id(x) for x in k))
    if t == "map":
        return (t, frozenset((_key_id(a), _key_id(b)) for a, b in k.items()))
    return (t, id(k))


class GrueMap:
    """An immutable insertion-ordered map. Build with ``GrueMap.of(pairs)``."""

    __slots__ = ("_items", "_index")

    def __init__(self, items: Iterable[tuple[Any, Any]] = ()):
        entries: list[tuple[Any, Any]] = []
        index: dict[tuple, int] = {}
        for k, v in items:
            kid = _key_id(k)
            if kid in index:
                entries[index[kid]] = (entries[index[kid]][0], v)
            else:
                index[kid] = len(entries)
                entries.append((k, v))
        self._items = tuple(entries)
        self._index = index

    @classmethod
    def of(cls, pairs: Iterable[tuple[Any, Any]]) -> "GrueMap":
        return cls(pairs)

    # --- lookup -----------------------------------------------------------

    def lookup(self, key: Any) -> tuple[bool, Any]:
        """``(found, value)``: lets callers tell a missing key from a nil value."""
        i = self._index.get(_key_id(key))
        if i is None:
            return False, None
        return True, self._items[i][1]

    def get(self, key: Any, default: Any = None) -> Any:
        found, value = self.lookup(key)
        return value if found else default

    def contains(self, key: Any) -> bool:
        return _key_id(key) in self._index

    # --- updates (each returns a new map) ---------------------------------

    def assoc(self, key: Any, value: Any) -> "GrueMap":
        return GrueMap([*self._items, (key, value)])

    def dissoc(self, key: Any) -> "GrueMap":
        kid = _key_id(key)
        return GrueMap([(k, v) for k, v in self._items if _key_id(k) != kid])

    # --- sequence protocol ------------------------------------------------

    def items(self) -> tuple[tuple[Any, Any], ...]:
        return self._items

    def keys(self) -> list[Any]:
        return [k for k, _ in self._items]

    def values(self) -> list[Any]:
        return [v for _, v in self._items]

    def __len__(self) -> int:
        return len(self._items)

    def __iter__(self) -> Iterator[Any]:
        return iter(self.keys())

    def __bool__(self) -> bool:  # an empty map is still a value
        return True

    # Python-level equality/hash (internal tables, state fingerprints). The
    # language's `=` is values_equal, which agrees with this.
    def __eq__(self, other: object) -> bool:
        if not isinstance(other, GrueMap):
            return NotImplemented
        return values_equal(self, other)

    def __hash__(self) -> int:
        return hash(frozenset((_key_id(k), _key_id(v)) for k, v in self._items))

    # Immutable: state snapshots (deepcopy) share it.
    def __copy__(self) -> "GrueMap":
        return self

    def __deepcopy__(self, memo: dict) -> "GrueMap":
        return self

    def __repr__(self) -> str:
        from .values import readable

        return readable(self)
