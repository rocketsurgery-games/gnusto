"""
Save and load game state (docs/grue-semantics.md section 9).

Saving and loading is the identity on every value Grue can hold. The file is
one human-readable form, written with the language's own printer
(``values.readable``) and read back with the language's own reader (``sexpr``)
read as quoted data (``expr.quote_to_data``), so the save format has no syntax
or parser of its own::

    ; Grue save file
    (save
      :version 2
      :game "Test Game"
      :objects (
        (@coin :location @vault :properties {:shiny true :tags (:a "b")})
        (@vault :location nil :properties {:lit true})
      )
      :queues (
        ("tick" 3)
      )
      :history ({:room @lobby :command "look" :actions ("look @lobby")
                 :results ("Done.") :narrative "..."})
      :summaries ("...")
    )

Everything the file holds is a Grue value. Properties are a map of keyword to
value; a queue entry is ``(event countdown)`` with ``nil`` for an indefinite
event, and queue order is the order events fire in (docs section 7). The agent
history (``:history``, ``:summaries``) is optional.

Only storable values are saved: nil, booleans, 64-bit integers, strings,
keywords, symbols, entities, and lists and maps of those. Anything else
(functions, effects, floats, a symbol the reader would not read back as that
same symbol) raises ``SaveError`` before any file is written; a save is never
silently altered. The file is read and written as UTF-8 bytes, so line endings
inside strings survive.

There is deliberately no compatibility with older save formats: a file whose
``:version`` is not ``SAVE_VERSION`` is rejected.
"""

from dataclasses import dataclass
from datetime import datetime
from pathlib import Path
from typing import Any, TYPE_CHECKING

from .errors import EvalError
from .expr import quote_to_data
from .gmap import GrueMap
from .sexpr import Keyword, SExprError, Symbol, entity, parse_all
from .values import I64_MAX, I64_MIN, readable, type_name, values_equal

if TYPE_CHECKING:
    from .runtime import GrueRuntime


# The format version. Bump it whenever the file layout changes.
SAVE_VERSION = 2

_HEADER = "; Grue save file"


class SaveError(EvalError, ValueError):
    """A value cannot be saved, or a save file cannot be read.

    An ``EvalError`` so the REPL reports it as an error rather than crashing.
    """


@dataclass
class SaveData:
    """Parsed save file data."""

    version: int
    game: str
    objects: dict[str, dict[str, Any]]  # name -> {"location": ..., "properties": {...}}
    queues: dict[str, int | None]  # event -> countdown, in firing order
    history: list[dict[str, Any]]  # turn records, keyed by field name
    summaries: list[str]  # narrative summary blocks


def get_save_dir(game_name: str) -> Path:
    """Get the save directory for a game, creating if needed."""
    save_dir = Path.home() / ".gnusto" / "saves" / game_name
    save_dir.mkdir(parents=True, exist_ok=True)
    return save_dir


def get_save_path(game_name: str, slot: str = "default") -> Path:
    """Get the full path for a save file."""
    save_dir = get_save_dir(game_name)
    # Sanitize slot name
    safe_slot = "".join(c for c in slot if c.isalnum() or c in "-_")
    if not safe_slot:
        safe_slot = "default"
    return save_dir / f"{safe_slot}.save.grue"


# --- Writing ------------------------------------------------------------------


def _reads_back(text: str, value: Any) -> bool:
    """True if the reader turns ``text`` back into exactly ``value``."""
    try:
        forms = parse_all(text)
    except SExprError:
        return False
    if len(forms) != 1:
        return False
    back = quote_to_data(forms[0])
    return type_name(back) == type_name(value) and values_equal(back, value)


def _check(value: Any, where: str) -> None:
    """Raise ``SaveError`` unless ``value`` is saved and read back unchanged."""
    t = type_name(value)
    if t in ("nil", "boolean"):
        return
    if t == "string":
        try:
            value.encode("utf-8")
        except UnicodeEncodeError:
            raise SaveError(f"{where}: string is not valid Unicode text") from None
    elif t == "integer":
        if not I64_MIN <= value <= I64_MAX:
            raise SaveError(f"{where}: integer {value} is outside the 64-bit range")
    elif t in ("keyword", "symbol", "entity"):
        text = readable(value)
        if not _reads_back(text, value):
            raise SaveError(f"{where}: {t} {text!r} does not read back as itself")
    elif t == "list":
        for i, item in enumerate(value):
            _check(item, f"{where}[{i}]")
    elif t == "map":
        for k, v in value.items():
            _check(k, f"{where} key")
            _check(v, f"{where} {readable(k)}")
    else:
        raise SaveError(f"{where}: a {t} value cannot be saved")


def _text(value: Any, where: str) -> str:
    """The saved form of one value."""
    _check(value, where)
    return readable(value)


def _entity_text(name: str, where: str) -> str:
    """An entity name (a ``str`` or ``Entity``) in its ``@name`` form."""
    return _text(entity(name), where)


def _turn_map(turn: Any) -> GrueMap:
    """One agent turn record (a ``gnusto.agent.TurnRecord``) as a map."""
    return GrueMap(
        [
            (Keyword("room"), turn.room),
            (Keyword("command"), turn.player_command),
            (Keyword("actions"), list(turn.actions)),
            (Keyword("results"), list(turn.results)),
            (Keyword("narrative"), turn.narrative),
        ]
    )


def render_save(
    runtime: "GrueRuntime",
    turn_history: list[Any] | None = None,
    summaries: list[str] | None = None,
) -> str:
    """The text of a save file for the runtime's current state."""
    game_name = runtime.world.name or "unknown"
    lines = [
        _HEADER,
        "(save",
        f"  :version {SAVE_VERSION}",
        f"  :game {_text(game_name, 'game name')}",
        "  :objects (",
    ]
    for name in sorted(runtime.state.objects):
        obj = runtime.state.objects[name]
        where = _entity_text(name, f"object {name}")
        loc = "nil" if obj.location is None else _entity_text(obj.location, f"{where} :location")
        props = GrueMap([(Keyword(k), v) for k, v in sorted(obj.properties.items())])
        lines.append(
            f"    ({where} :location {loc} :properties {_text(props, where + ' :properties')})"
        )
    lines.append("  )")

    lines.append("  :queues (")
    for event, countdown in runtime.state.queues.items():
        where = f"queue {event}"
        if countdown is not None and (
            type_name(countdown) != "integer" or not I64_MIN <= countdown <= I64_MAX
        ):
            raise SaveError(f"{where}: countdown {countdown!r} is not an integer or nil")
        lines.append(f"    ({_text(event, where)} {_text(countdown, where)})")
    lines.append("  )")

    if turn_history:
        lines.append("  :history (")
        for i, turn in enumerate(turn_history):
            lines.append(f"    {_text(_turn_map(turn), f'history turn {i + 1}')}")
        lines.append("  )")
    if summaries:
        lines.append("  :summaries (")
        for i, summary in enumerate(summaries):
            lines.append(f"    {_text(summary, f'summary {i + 1}')}")
        lines.append("  )")

    lines.append(")")
    return "\n".join(lines) + "\n"


def save_game(
    runtime: "GrueRuntime",
    slot: str = "default",
    turn_history: list[Any] | None = None,
    summaries: list[str] | None = None,
) -> Path:
    """
    Save game state to a file.

    Args:
        runtime: The GrueRuntime to save
        slot: Save slot name (default: "default")
        turn_history: Optional list of TurnRecord objects from agent
        summaries: Optional list of narrative summary strings

    Returns:
        Path to the saved file

    Raises:
        SaveError: A value in the state cannot be saved; no file is written.
    """
    text = render_save(runtime, turn_history, summaries)
    path = get_save_path(runtime.world.name or "unknown", slot)
    path.write_bytes(text.encode("utf-8"))
    return path


# --- Reading ------------------------------------------------------------------


def _fields(
    items: list[Any], required: tuple[str, ...], optional: tuple[str, ...], what: str
) -> dict[str, Any]:
    """``:key value ...`` pairs as a dict, rejecting anything unexpected."""
    if len(items) % 2:
        raise SaveError(f"{what}: expected :key value pairs")
    fields: dict[str, Any] = {}
    for key, value in zip(items[0::2], items[1::2]):
        if not isinstance(key, Keyword):
            raise SaveError(f"{what}: expected a :keyword, got {readable(key)}")
        if key.name not in required + optional:
            raise SaveError(f"{what}: unknown field :{key.name}")
        if key.name in fields:
            raise SaveError(f"{what}: duplicate field :{key.name}")
        fields[key.name] = value
    for name in required:
        if name not in fields:
            raise SaveError(f"{what}: missing field :{name}")
    return fields


def _expect(value: Any, kind: str, what: str) -> Any:
    if type_name(value) != kind:
        raise SaveError(f"{what}: expected a {kind}, got {readable(value)}")
    return value


def _keyword_map(m: GrueMap, what: str) -> dict[str, Any]:
    """A map keyed by keywords as a dict keyed by their names."""
    out: dict[str, Any] = {}
    for k, v in m.items():
        _expect(k, "keyword", f"{what} key")
        out[k.name] = v
    return out


def decode_save(text: str) -> SaveData:
    """Read the text of a save file."""
    try:
        forms = parse_all(text)
    except SExprError as e:
        raise SaveError(f"Invalid save file: {e}") from None
    if len(forms) != 1:
        raise SaveError("Invalid save file: expected exactly one (save ...) form")
    form = quote_to_data(forms[0])
    if not (isinstance(form, list) and form and isinstance(form[0], Symbol) and form[0].name == "save"):
        raise SaveError("Invalid save file: expected (save ...)")

    # The version comes first: a file of another version has other fields.
    data = _fields(form[1:], ("version",), ("game", "objects", "queues", "history", "summaries"), "save")
    version = data["version"]
    if version != SAVE_VERSION or type_name(version) != "integer":
        raise SaveError(
            f"Unsupported save version {readable(version)} (this build reads {SAVE_VERSION})"
        )
    for name in ("game", "objects", "queues"):
        if name not in data:
            raise SaveError(f"save: missing field :{name}")
    game = _expect(data["game"], "string", "save :game")

    objects: dict[str, dict[str, Any]] = {}
    for entry in _expect(data["objects"], "list", "save :objects"):
        if not (isinstance(entry, list) and entry):
            raise SaveError(f"save :objects: expected (@name :location ... :properties ...), got {readable(entry)}")
        name = _expect(entry[0], "entity", "save :objects entry")
        what = f"object {name}"
        fields = _fields(entry[1:], ("location", "properties"), (), what)
        location = fields["location"]
        if location is not None:
            _expect(location, "entity", f"{what} :location")
        properties = _keyword_map(_expect(fields["properties"], "map", f"{what} :properties"), what)
        if name in objects:
            raise SaveError(f"save :objects: {name} appears twice")
        objects[name] = {"location": location, "properties": properties}

    queues: dict[str, int | None] = {}
    for entry in _expect(data["queues"], "list", "save :queues"):
        if not (isinstance(entry, list) and len(entry) == 2):
            raise SaveError(f"save :queues: expected (event countdown), got {readable(entry)}")
        event, countdown = entry
        if type_name(event) not in ("string", "entity"):
            raise SaveError(f"save :queues: event must be a string or entity, got {readable(event)}")
        if countdown is not None:
            _expect(countdown, "integer", f"queue {event} countdown")
        if event in queues:
            raise SaveError(f"save :queues: {readable(event)} appears twice")
        queues[event] = countdown

    history = [
        _keyword_map(_expect(turn, "map", "save :history entry"), "history turn")
        for turn in _expect(data.get("history", []), "list", "save :history")
    ]
    summaries = [
        _expect(s, "string", "save :summaries entry")
        for s in _expect(data.get("summaries", []), "list", "save :summaries")
    ]
    return SaveData(
        version=version,
        game=game,
        objects=objects,
        queues=queues,
        history=history,
        summaries=summaries,
    )


def parse_save_file(path: Path) -> SaveData:
    """Parse a save file into SaveData."""
    try:
        text = path.read_bytes().decode("utf-8")
    except UnicodeDecodeError as e:
        raise SaveError(f"Invalid save file {path.name}: {e}") from None
    return decode_save(text)


def load_game(
    runtime: "GrueRuntime",
    slot: str = "default",
) -> tuple[list[dict[str, Any]], list[str], list[str]]:
    """
    Load game state from a file.

    The file is read completely before the runtime is touched, so a bad file
    leaves the running game as it was.

    Args:
        runtime: The GrueRuntime to load into
        slot: Save slot name (default: "default")

    Returns:
        Tuple of (turn_history as dicts, summaries list, list of warnings)

    Raises:
        FileNotFoundError: If save file doesn't exist
        SaveError: If the file is not a readable save of this format version
    """
    game_name = runtime.world.name or "unknown"
    path = get_save_path(game_name, slot)

    if not path.exists():
        raise FileNotFoundError(f"Save file not found: {path}")

    save_data = parse_save_file(path)
    warnings = []

    # Check game name matches
    if save_data.game != game_name:
        warnings.append(f"Save is for '{save_data.game}', loading into '{game_name}'")

    # Reset runtime to initial state
    runtime.reset()

    # Apply saved object states
    for obj_name, obj_data in save_data.objects.items():
        if obj_name not in runtime.state.objects:
            warnings.append(f"Unknown object {obj_name}, skipping")
            continue
        obj_state = runtime.state.objects[obj_name]
        obj_state.location = obj_data["location"]
        obj_state.properties.update(obj_data["properties"])

    # Apply saved queues, in saved (firing) order
    runtime.state.queues.clear()
    for event, countdown in save_data.queues.items():
        if event not in runtime.world.events:
            warnings.append(f"Unknown event {event}, skipping")
            continue
        runtime.state.queues[event] = countdown

    return save_data.history, save_data.summaries, warnings


def list_saves(game_name: str) -> list[tuple[str, str, Path]]:
    """
    List available saves for a game, newest first.

    Returns:
        List of (slot_name, saved-at timestamp, path) tuples. The timestamp is
        the file's modification time: the file holds only game state, so saving
        an unchanged state writes identical bytes.
    """
    save_dir = get_save_dir(game_name)
    saves = []
    for path in save_dir.glob("*.save.grue"):
        slot = path.stem.replace(".save", "")
        stamp = datetime.fromtimestamp(path.stat().st_mtime).isoformat(timespec="seconds")
        saves.append((slot, stamp, path))
    return sorted(saves, key=lambda x: x[1], reverse=True)
