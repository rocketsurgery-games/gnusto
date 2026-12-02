"""Effect and outcome values (docs/grue-semantics.md section 6).

Grue code is pure. An effect or outcome is a *value* built by an ordinary
function call with evaluated arguments:

    (effects
      (move ?self ?actor)
      (narrate "Taken.")
      (success))

Each constructor returns an instance of one of the classes below, with one
field per argument. The runtime's ``EffectInterpreter`` applies a built
``EffectList``; nothing here touches game state.

The vocabulary is closed:

* **mutations** (``MutationKind``): move, take, set, set-in, inc, dec, queue,
  dequeue, expose
* **output**: narrate, say, focus, reveal, emphasize, splash, sfx
* **outcomes**: success, blocked, redirect, default, victory

The Rust port mirrors the mutations as ``enum Mutation``.
"""

from __future__ import annotations

from dataclasses import dataclass, field
from enum import Enum
from typing import Any, Callable, ClassVar, Iterable

from .errors import ArityError, BadEffectError, GrueTypeError
from .gmap import GrueMap
from .sexpr import Entity, Keyword, Symbol
from .values import is_int, type_name


class MutationKind(Enum):
    """The closed set of state changes an effect list can make."""

    MOVE = "move"
    TAKE = "take"
    SET = "set"
    SET_IN = "set-in"
    INC = "inc"
    DEC = "dec"
    QUEUE = "queue"
    DEQUEUE = "dequeue"
    EXPOSE = "expose"


# --- Value classes -------------------------------------------------------------


@dataclass(frozen=True)
class Effect:
    """Base of every effect and outcome value.

    ``name`` is the constructor's name. ``args()`` returns the constructor
    arguments in call order, which is how the value prints and compares.
    """

    name: ClassVar[str]

    def args(self) -> list[Any]:
        raise NotImplementedError


@dataclass(frozen=True)
class Mutation(Effect):
    """A state change. Subclasses name their ``kind``."""

    kind: ClassVar[MutationKind]


@dataclass(frozen=True)
class Move(Mutation):
    obj: Entity
    dest: Entity | None  # nil removes the object from the world
    name: ClassVar[str] = "move"
    kind: ClassVar[MutationKind] = MutationKind.MOVE

    def args(self) -> list[Any]:
        return [self.obj, self.dest]


@dataclass(frozen=True)
class Take(Mutation):
    obj: Entity
    name: ClassVar[str] = "take"
    kind: ClassVar[MutationKind] = MutationKind.TAKE

    def args(self) -> list[Any]:
        return [self.obj]


@dataclass(frozen=True)
class Set(Mutation):
    obj: Entity
    prop: Keyword
    value: Any
    name: ClassVar[str] = "set"
    kind: ClassVar[MutationKind] = MutationKind.SET

    def args(self) -> list[Any]:
        return [self.obj, self.prop, self.value]


@dataclass(frozen=True)
class SetIn(Mutation):
    obj: Entity
    path: tuple  # (property key ...), a non-empty list of keywords
    value: Any
    name: ClassVar[str] = "set-in"
    kind: ClassVar[MutationKind] = MutationKind.SET_IN

    def args(self) -> list[Any]:
        return [self.obj, list(self.path), self.value]


@dataclass(frozen=True)
class Inc(Mutation):
    obj: Entity
    prop: Keyword
    amount: int | None = None  # None: not given, means 1
    name: ClassVar[str] = "inc"
    kind: ClassVar[MutationKind] = MutationKind.INC

    def args(self) -> list[Any]:
        return [self.obj, self.prop] + ([] if self.amount is None else [self.amount])


@dataclass(frozen=True)
class Dec(Mutation):
    obj: Entity
    prop: Keyword
    amount: int | None = None
    name: ClassVar[str] = "dec"
    kind: ClassVar[MutationKind] = MutationKind.DEC

    def args(self) -> list[Any]:
        return [self.obj, self.prop] + ([] if self.amount is None else [self.amount])


@dataclass(frozen=True)
class Queue(Mutation):
    event: Entity
    countdown: int | None = None  # None: indefinite
    name: ClassVar[str] = "queue"
    kind: ClassVar[MutationKind] = MutationKind.QUEUE

    def args(self) -> list[Any]:
        return [self.event] + ([] if self.countdown is None else [self.countdown])


@dataclass(frozen=True)
class Dequeue(Mutation):
    event: Entity
    name: ClassVar[str] = "dequeue"
    kind: ClassVar[MutationKind] = MutationKind.DEQUEUE

    def args(self) -> list[Any]:
        return [self.event]


@dataclass(frozen=True)
class Expose(Mutation):
    obj: Entity
    name: ClassVar[str] = "expose"
    kind: ClassVar[MutationKind] = MutationKind.EXPOSE

    def args(self) -> list[Any]:
        return [self.obj]


@dataclass(frozen=True)
class Output(Effect):
    """Player-facing output. The game picks the category, the renderer the look."""


@dataclass(frozen=True)
class Narrate(Output):
    text: str
    name: ClassVar[str] = "narrate"

    def args(self) -> list[Any]:
        return [self.text]


@dataclass(frozen=True)
class Emphasize(Output):
    text: str
    name: ClassVar[str] = "emphasize"

    def args(self) -> list[Any]:
        return [self.text]


@dataclass(frozen=True)
class Sfx(Output):
    text: str
    name: ClassVar[str] = "sfx"

    def args(self) -> list[Any]:
        return [self.text]


@dataclass(frozen=True)
class Say(Output):
    speaker: Entity
    text: str
    name: ClassVar[str] = "say"

    def args(self) -> list[Any]:
        return [self.speaker, self.text]


@dataclass(frozen=True)
class Focus(Output):
    entity: Entity
    text: str
    name: ClassVar[str] = "focus"

    def args(self) -> list[Any]:
        return [self.entity, self.text]


@dataclass(frozen=True)
class Reveal(Output):
    entity: Entity
    text: str
    name: ClassVar[str] = "reveal"

    def args(self) -> list[Any]:
        return [self.entity, self.text]


@dataclass(frozen=True)
class Splash(Output):
    entity: Entity | None
    text: str
    name: ClassVar[str] = "splash"

    def args(self) -> list[Any]:
        return ([] if self.entity is None else [self.entity]) + [self.text]


@dataclass(frozen=True)
class Outcome(Effect):
    """How an action or event ends. An effect list has exactly one."""


def _outcome_args(message: str | None, context: GrueMap) -> list[Any]:
    out: list[Any] = [] if message is None else [message]
    if len(context):
        out += [Keyword("context"), context]
    return out


@dataclass(frozen=True)
class Success(Outcome):
    message: str | None = None
    context: GrueMap = field(default_factory=GrueMap)
    name: ClassVar[str] = "success"

    def args(self) -> list[Any]:
        return _outcome_args(self.message, self.context)


@dataclass(frozen=True)
class Blocked(Outcome):
    message: str | None = None
    context: GrueMap = field(default_factory=GrueMap)
    name: ClassVar[str] = "blocked"

    def args(self) -> list[Any]:
        return _outcome_args(self.message, self.context)


@dataclass(frozen=True)
class Victory(Outcome):
    """A success that also records the win (context ``victory true``)."""

    message: str | None = None
    context: GrueMap = field(default_factory=GrueMap)
    name: ClassVar[str] = "victory"

    def args(self) -> list[Any]:
        return _outcome_args(self.message, self.context)


@dataclass(frozen=True)
class Default(Outcome):
    """Decline: let the next behavior, or the engine's default action, run."""

    context: GrueMap = field(default_factory=GrueMap)
    name: ClassVar[str] = "default"

    def args(self) -> list[Any]:
        return _outcome_args(None, self.context)


@dataclass(frozen=True)
class Redirect(Outcome):
    """Do another action instead: ``(redirect TARGET :verb ARG ...)``."""

    target: Entity
    verb: Keyword
    action_args: tuple = ()
    name: ClassVar[str] = "redirect"

    def args(self) -> list[Any]:
        return [self.target, self.verb, *self.action_args]


@dataclass(frozen=True)
class RedirectTo(Outcome):
    """Reroute a movement through a barrier to another room: ``(redirect :to ROOM)``."""

    room: Entity
    name: ClassVar[str] = "redirect"

    def args(self) -> list[Any]:
        return [Keyword("to"), self.room]


@dataclass(frozen=True)
class EffectList:
    """A built effect list: effects and outcomes, with exactly one outcome."""

    items: tuple[Effect, ...]

    @property
    def outcome(self) -> Outcome:
        return next(i for i in self.items if isinstance(i, Outcome))

    def args(self) -> list[Any]:
        return list(self.items)


EffectList.name = "effects"  # type: ignore[attr-defined]


# --- Argument checking -----------------------------------------------------------


def _arity(name: str, args: list, lo: int, hi: int | None = None) -> None:
    hi = lo if hi is None else hi
    if lo <= len(args) <= hi:
        return
    want = str(lo) if lo == hi else f"{lo}-{hi}"
    raise ArityError(f"'{name}' expects {want} arguments, got {len(args)}")


def _want(name: str, what: str, v: Any, ok: bool) -> Any:
    if not ok:
        raise GrueTypeError(f"'{name}' expects {what}, got {type_name(v)}")
    return v


def _entity(name: str, v: Any) -> Entity:
    return _want(name, "an entity", v, isinstance(v, Entity))


def _entity_or_nil(name: str, v: Any) -> Entity | None:
    return _want(name, "an entity or nil", v, v is None or isinstance(v, Entity))


def _text(name: str, v: Any) -> str:
    return _want(name, "a string", v, isinstance(v, str) and not isinstance(v, Entity))


def _prop(name: str, v: Any) -> Keyword:
    return _want(name, "a keyword property", v, isinstance(v, Keyword))


def _int(name: str, what: str, v: Any) -> int:
    return _want(name, what, v, is_int(v))


def _context(name: str, v: Any) -> GrueMap:
    _want(name, "a map after :context", v, isinstance(v, GrueMap))
    for k in v.keys():
        if not isinstance(k, Keyword):
            raise GrueTypeError(
                f"':context' keys must be keywords, got {type_name(k)}"
            )
    return v


def _message_and_context(name: str, args: list) -> tuple[str | None, GrueMap]:
    """``[MESSAGE] [:context MAP]`` as taken by success, blocked and victory."""
    message = None
    if args and not isinstance(args[0], Keyword):
        message = _text(name, args[0])
        args = args[1:]
    return message, _options(name, args)


def _options(name: str, args: list) -> GrueMap:
    if not args:
        return GrueMap()
    if len(args) == 2 and args[0] == Keyword("context"):
        return _context(name, args[1])
    raise ArityError(
        f"'{name}' takes [message] [:context {{...}}], got {len(args)} extra arguments"
    )


# --- Constructors ----------------------------------------------------------------


def _c_move(args: list) -> Move:
    _arity("move", args, 2)
    return Move(_entity("move", args[0]), _entity_or_nil("move", args[1]))


def _c_take(args: list) -> Take:
    _arity("take", args, 1)
    return Take(_entity("take", args[0]))


def _c_set(args: list) -> Set:
    _arity("set", args, 3)
    return Set(_entity("set", args[0]), _prop("set", args[1]), args[2])


def _c_set_in(args: list) -> SetIn:
    _arity("set-in", args, 3)
    path = _want("set-in", "a non-empty list path", args[1],
                 isinstance(args[1], (list, tuple)) and len(args[1]) > 0)
    return SetIn(_entity("set-in", args[0]), tuple(path), args[2])


def _c_inc(args: list) -> Inc:
    _arity("inc", args, 2, 3)
    amount = _int("inc", "an integer amount", args[2]) if len(args) > 2 else None
    return Inc(_entity("inc", args[0]), _prop("inc", args[1]), amount)


def _c_dec(args: list) -> Dec:
    _arity("dec", args, 2, 3)
    amount = _int("dec", "an integer amount", args[2]) if len(args) > 2 else None
    return Dec(_entity("dec", args[0]), _prop("dec", args[1]), amount)


def _c_queue(args: list) -> Queue:
    _arity("queue", args, 1, 2)
    countdown = None
    if len(args) > 1 and args[1] is not None:
        countdown = _int("queue", "an integer countdown or nil", args[1])
    return Queue(_entity("queue", args[0]), countdown)


def _c_dequeue(args: list) -> Dequeue:
    _arity("dequeue", args, 1)
    return Dequeue(_entity("dequeue", args[0]))


def _c_expose(args: list) -> Expose:
    _arity("expose", args, 1)
    return Expose(_entity("expose", args[0]))


def _text_only(cls: type[Output]) -> Callable[[list], Output]:
    def build(args: list) -> Output:
        _arity(cls.name, args, 1)
        return cls(_text(cls.name, args[0]))  # type: ignore[call-arg]

    return build


def _entity_text(cls: type[Output]) -> Callable[[list], Output]:
    def build(args: list) -> Output:
        _arity(cls.name, args, 2)
        return cls(_entity(cls.name, args[0]), _text(cls.name, args[1]))  # type: ignore[call-arg]

    return build


def _c_splash(args: list) -> Splash:
    _arity("splash", args, 1, 2)
    if len(args) == 1:
        return Splash(None, _text("splash", args[0]))
    return Splash(_entity("splash", args[0]), _text("splash", args[1]))


def _c_success(args: list) -> Success:
    return Success(*_message_and_context("success", args))


def _c_blocked(args: list) -> Blocked:
    return Blocked(*_message_and_context("blocked", args))


def _c_victory(args: list) -> Victory:
    return Victory(*_message_and_context("victory", args))


def _c_default(args: list) -> Default:
    return Default(_options("default", args))


def _c_redirect(args: list) -> Outcome:
    if not args:
        raise ArityError("'redirect' expects a target and a verb, or :to ROOM")
    if args[0] == Keyword("to"):
        _arity("redirect", args, 2)
        return RedirectTo(_entity("redirect", args[1]))
    if len(args) < 2:
        raise ArityError("'redirect' expects at least 2 arguments (target :verb ...)")
    verb = _want("redirect", "a keyword verb", args[1], isinstance(args[1], Keyword))
    return Redirect(_entity("redirect", args[0]), verb, tuple(args[2:]))


CONSTRUCTORS: dict[str, Callable[[list], Effect]] = {
    "move": _c_move,
    "take": _c_take,
    "set": _c_set,
    "set-in": _c_set_in,
    "inc": _c_inc,
    "dec": _c_dec,
    "queue": _c_queue,
    "dequeue": _c_dequeue,
    "expose": _c_expose,
    "narrate": _text_only(Narrate),
    "emphasize": _text_only(Emphasize),
    "sfx": _text_only(Sfx),
    "say": _entity_text(Say),
    "focus": _entity_text(Focus),
    "reveal": _entity_text(Reveal),
    "splash": _c_splash,
    "success": _c_success,
    "blocked": _c_blocked,
    "victory": _c_victory,
    "default": _c_default,
    "redirect": _c_redirect,
}


# --- (effects ...) ---------------------------------------------------------------


def flatten_effects(v: Any) -> list[Effect]:
    """The effects and outcomes inside ``v``: an effect, an effect list, nil, or
    a list of those, spliced in order (nil dropped)."""
    out: list[Effect] = []
    _flatten(v, out)
    return out


def _flatten(v: Any, out: list[Effect]) -> None:
    if v is None:
        return
    if isinstance(v, Effect):
        out.append(v)
    elif isinstance(v, EffectList):
        out.extend(v.items)
    elif isinstance(v, (list, tuple)):
        for x in v:
            _flatten(x, out)
    else:
        raise BadEffectError(
            f"'effects' takes effects, outcomes and lists of them, got {type_name(v)}"
        )


def build_effects(args: Iterable[Any]) -> EffectList:
    """``(effects E ...)``: splice nested effect lists and plain lists of
    effects, drop nil, and require exactly one outcome."""
    items: list[Effect] = []
    for a in args:
        _flatten(a, items)
    return validate(items)


def validate(items: list[Effect]) -> EffectList:
    outcomes = [i for i in items if isinstance(i, Outcome)]
    if len(outcomes) != 1:
        raise BadEffectError(
            f"an effect list needs exactly one outcome "
            f"(success, blocked, redirect, default or victory), got {len(outcomes)}"
        )
    return EffectList(tuple(items))


def as_effect_list(v: Any) -> EffectList | None:
    """A behavior or event body's value as an effect list: an ``EffectList``, or
    a single outcome (the list holding only it). None if it is neither."""
    if isinstance(v, EffectList):
        return v
    if isinstance(v, Outcome):
        return EffectList((v,))
    return None
