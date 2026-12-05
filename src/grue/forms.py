"""
GRUE Form Handlers - Interpret top-level S-expression forms into GrueWorld.

Each form handler is a function that processes a specific top-level form
(world, room, object, etc.) and updates the GrueWorld datastructure.

Form handlers are registered via the @form decorator and dispatched by
FormDispatcher.dispatch().
"""

from dataclasses import dataclass, field
from typing import Any, Callable, Protocol

from .gmap import GrueMap
from .sexpr import Keyword, SExpr, SList, SMap, Symbol, entity, fn_body, parse_param_list


class FormParseError(Exception):
    """Error during form interpretation."""

    pass


# Type aliases for form handlers
class FormHandler(Protocol):
    """Protocol for form handler functions."""

    def __call__(self, expr: SList, world: "GrueWorld") -> None: ...


# Form handler registry
_form_handlers: dict[str, FormHandler] = {}


def form(name: str) -> Callable[[FormHandler], FormHandler]:
    """Decorator to register a form handler.

    Usage:
        @form("room")
        def parse_room(expr: SList, world: GrueWorld) -> None:
            ...
    """

    def decorator(fn: FormHandler) -> FormHandler:
        _form_handlers[name.lower()] = fn
        return fn

    return decorator


def get_form_handler(name: str) -> FormHandler | None:
    """Get a registered form handler by name."""
    return _form_handlers.get(name.lower())


def list_form_handlers() -> list[str]:
    """List all registered form handler names."""
    return sorted(_form_handlers.keys())


# === Dataclasses (moved from parser.py for shared access) ===


@dataclass
class GrueExit:
    """An exit from a room."""

    direction: str
    to: str | None = None  # Destination room (None for a message-only blocked exit)
    via: str | None = None  # Door/boundary object
    when: SExpr | None = None  # Optional condition
    blocked: str | None = None  # Message-only blocked exit (ZIL string/SORRY exit)


@dataclass
class GrueBehavior:
    """A behavior definition for a specific verb.

    Behaviors are functions with explicit parameters:
        :give (fn (?item) (if (held? ?item) (success) (blocked "You're not holding that.")))
        :take (fn () (success))

    The body can be any expression - not limited to (cond ...).
    Common patterns:
        - (cond ...) for multiple branches
        - (if ...) for simple conditionals
        - (success) / (blocked ...) for direct results

    Auto-bound symbols (not in params):
        ?self  - The object whose behavior is invoked
        ?actor - Who is performing the action (usually @player)
    """

    verb: str
    params: list[str] = field(default_factory=list)  # Parameter names (without ?)
    param_types: dict[str, str] = field(
        default_factory=dict
    )  # Explicit type annotations
    body: SExpr | None = None  # The function body expression


@dataclass
class GrueRoom:
    """A room definition.

    Rooms can have behaviors just like objects. The most common is :before-action,
    which runs before any action in the room and can block or redirect it.

    Nested forms (def, defn) can be placed inside the room to define scoped
    bindings that are only visible within this room's behaviors.

    Description (:description):
        Can be a string or a function that returns a string:
        :description "Dusty Room"
        :description (fn () (str (if (:lit ?self) "Bright" "Dark") " Room"))

    Long description (:ldesc):
        Can be a string or a function that returns a string:
        :ldesc "A dusty room with cobwebs."
        :ldesc (fn () (str "The door is " (if (:open @door) "open" "closed") "."))

    Render spec (:render):
        A variant selector. A function returning a variant tag keyword, a literal
        keyword tag, or a literal string for a verbatim shared key:
        :render :lit
        :render (fn () (if (:lit ?self) :lit :dark))
        :render "shared-room-image"   ; verbatim key (escape hatch)

    Render brief (:rdesc):
        A string or a (:variant "brief" ...) map describing the scene for image
        generation / artist briefs, distinct from the player-facing
        :description. Falls back to :description when absent.
        :rdesc "A dingy 1980s computer lab, fluorescent-lit, empty of people."
    """

    name: str
    description: SExpr | None = None  # Short description: string or (fn () ...)
    ldesc: SExpr | None = None  # Long description: string or (fn () ...)
    flags: list[str] = field(default_factory=list)
    exits: list[GrueExit] = field(default_factory=list)
    properties: dict[str, Any] = field(default_factory=dict)
    behaviors: list["GrueBehavior"] = field(default_factory=list)
    nested_forms: list[SExpr] = field(
        default_factory=list
    )  # (def ...), (defn ...) etc.
    visible: list[str] = field(
        default_factory=list
    )  # Objects visible in this room (via :visible)
    render: SExpr | None = None  # :render variant selector: token string or (fn () ...)
    rdesc: "str | dict[str, Any] | None" = None  # brief string or variant->brief map


@dataclass
class GrueObject:
    """An object definition.

    Nested forms (def, defn) can be placed inside the object to define scoped
    bindings that are only visible within this object's behaviors.

    Example:
        (object @door
          (def closed-desc "The door is closed.")
          (defn check-locked () (has-flag? ?self LOCKED))

          :description closed-desc
          :behaviors (
            :open (fn () (if (check-locked) (blocked) (success)))))

    Description (:description):
        Can be a string or a function that returns a string:
        :description "a brass lantern"
        :description (fn () (str "a " (if (:lit ?self) "glowing" "dark") " lantern"))

    Long description (:ldesc):
        Can be a string or a function that returns a string:
        :ldesc "A brass lantern with glass panels."
        :ldesc (fn () (str "The lantern is " (if (:lit ?self) "glowing" "dark") "."))

    Render spec (:render):
        A variant selector. A function returning a variant tag keyword, a literal
        keyword tag, or a literal string for a verbatim shared key:
        :render :lit
        :render (fn () (if (:lit ?self) :lit :dark))
        :render "shared-image"   ; verbatim key (escape hatch)

    Render brief (:rdesc):
        A string or a (:variant "brief" ...) map describing the subject for image
        generation / artist briefs, distinct from the player-facing
        :description. Falls back to :description when absent. Fixed objects may
        carry contextual briefs (in-situ); movable objects neutral (white
        background).
        :rdesc "A brass lantern with glass panels, on a solid white background."
    """

    name: str
    description: SExpr | None = None  # Short description: string or (fn () ...)
    ldesc: SExpr | None = None  # Long description: string or (fn () ...)
    location: str | None = None
    flags: list[str] = field(default_factory=list)
    properties: dict[str, Any] = field(default_factory=dict)
    behaviors: list[GrueBehavior] = field(default_factory=list)
    nested_forms: list[SExpr] = field(
        default_factory=list
    )  # (def ...), (defn ...) etc.
    render: SExpr | None = None  # :render variant selector: token string or (fn () ...)
    rdesc: "str | dict[str, Any] | None" = None  # brief string or variant->brief map


@dataclass
class GrueVictory:
    """Victory condition."""

    when: SExpr
    context: list[tuple[str, Any]] = field(default_factory=list)


@dataclass
class GrueDefeat:
    """Defeat condition."""

    name: str
    when: SExpr
    context: list[tuple[str, Any]] = field(default_factory=list)


@dataclass
class GrueEvent:
    """Turn-based event handler (like ZIL interrupts).

    Events run once per turn when queued. The body is evaluated like
    a behavior - typically a (cond ...) that returns success/blocked
    or an `(effects ...)` list.

    Example:
        (event hacker-helps
          :location @terminal-room   ; Only fires when player is here
          :on-turn (cond
            ((= (:help-stage @hacker) 1)
              (effects (set @hacker :help-stage 2) (success :context {:stage 2})))
            (true
              (effects (dequeue @hacker-helps) (success)))))
    """

    name: str
    location: str | None  # If set, event only fires when player is here
    body: SExpr | None = None  # The :on-turn handler expression
    nested_forms: list[SExpr] = field(
        default_factory=list
    )  # (def ...), (defn ...) etc.
    rdesc: "str | dict[str, Any] | None" = None  # beat brief catalog (tag -> brief)


@dataclass
class GrueFunction:
    """A named function defined with (defn name (params) body)."""

    name: str
    params: list[str]
    body: SExpr


@dataclass
class GrueWorld:
    """
    Complete GRUE world definition.
    """

    name: str = ""
    description: str = ""
    intro: str = ""  # Introductory text shown at game start
    player: str = ""  # Entity name of the player (e.g., "@player")
    rooms: dict[str, GrueRoom] = field(default_factory=dict)
    objects: dict[str, GrueObject] = field(default_factory=dict)
    victory: GrueVictory | None = None
    defeat: dict[str, GrueDefeat] = field(default_factory=dict)
    defaults: dict[str, GrueBehavior] = field(
        default_factory=dict
    )  # verb -> default behavior
    constants: dict[str, Any] = field(
        default_factory=dict
    )  # unevaluated value expressions of the top-level (def name value) forms
    definitions: list[tuple[str, str]] = field(
        default_factory=list
    )  # top-level ("def" | "defn", name) in definition order (docs/grue-semantics.md section 2)
    events: dict[str, GrueEvent] = field(
        default_factory=dict
    )  # name -> turn-based event handler
    functions: dict[str, GrueFunction] = field(
        default_factory=dict
    )  # name -> function definition
    visual_style: dict[str, Any] = field(
        default_factory=dict
    )  # world-level render style (:prompt, :palette, :aspect-ratio, ...)
    dark_message: str = "It is pitch black."  # shown when the player's room is unlit
    start_events: list[str] = field(
        default_factory=list
    )  # events queued (indefinitely) at game start — always-on background events


# === Helper functions for form handlers ===


def parse_entity_body(
    items: list[SExpr], entity_type: str
) -> tuple[list[SExpr], dict[str, SExpr]]:
    """Parse entity body into nested forms and keyword arguments.

    Handles interleaved nested forms (def, defn) and keyword arguments.
    Raises errors for unexpected items or misplaced forms.

    Args:
        items: List of items after entity name
        entity_type: Name of entity type for error messages (e.g., "object", "room")

    Returns:
        (nested_forms, kwargs)
    """
    nested_forms: list[SExpr] = []
    kwargs: dict[str, SExpr] = {}

    # Known nested form types
    nested_form_types = {"def", "defn"}

    i = 0
    while i < len(items):
        item = items[i]

        if isinstance(item, Keyword):
            # Keyword argument - consume key and value
            key = item.name
            if i + 1 >= len(items):
                raise FormParseError(
                    f"Missing value for keyword :{key} in {entity_type}"
                )
            kwargs[key] = items[i + 1]
            i += 2

        elif isinstance(item, SList) and len(item) > 0 and isinstance(item[0], Symbol):
            form_name = item[0].name
            if form_name in nested_form_types:
                # It's a nested form like (def ...) or (defn ...). It is read
                # with the same rules as a top-level one, so a malformed one is
                # a load error here, never silently skipped at run time.
                (read_def if form_name == "def" else read_defn)(item)
                nested_forms.append(item)
                i += 1
            else:
                raise FormParseError(
                    f"Unexpected form ({form_name} ...) in {entity_type} body. "
                    f"Only {nested_form_types} forms are allowed. "
                    f"Did you mean to use a keyword like :{form_name}?"
                )
        else:
            raise FormParseError(
                f"Unexpected item in {entity_type} body: {item}. "
                f"Expected keyword argument (like :description) or nested form (like (def ...))."
            )

    return nested_forms, kwargs


def separate_nested_forms(items: list[SExpr]) -> tuple[list[SExpr], list[SExpr]]:
    """Separate nested forms from keyword arguments.

    DEPRECATED: Use parse_entity_body() instead for better error handling.

    Items before the first keyword are treated as nested forms (e.g., (def ...), (defn ...)).
    Items starting from the first keyword are kwargs.

    Returns:
        (nested_forms, remaining_items)
    """
    nested_forms = []
    for i, item in enumerate(items):
        if isinstance(item, Keyword):
            # Found first keyword - rest are kwargs
            return nested_forms, items[i:]
        elif isinstance(item, SList) and len(item) > 0 and isinstance(item[0], Symbol):
            # It's a nested form like (def ...) or (defn ...)
            nested_forms.append(item)
        else:
            # Something else - stop collecting nested forms
            return nested_forms, items[i:]
    # All items were nested forms
    return nested_forms, []


def parse_kwargs(items: list[SExpr]) -> dict[str, SExpr]:
    """Parse Clojure-style keyword arguments from a list."""
    kwargs: dict[str, SExpr] = {}
    i = 0
    while i < len(items):
        if isinstance(items[i], Keyword):
            key = items[i].name
            if i + 1 >= len(items):
                raise FormParseError(f"Missing value for keyword :{key}")
            kwargs[key] = items[i + 1]
            i += 2
        else:
            # Positional argument encountered - stop parsing kwargs
            break
    return kwargs


def expect_symbol(expr: SExpr, what: str) -> str:
    """Expect a symbol and return its name (an Entity for ``@name``)."""
    if isinstance(expr, Symbol):
        return entity(expr.name) if expr.name.startswith("@") else expr.name
    raise FormParseError(f"Expected {what} (symbol), got {expr}")


def expect_string(expr: SExpr, what: str) -> str:
    """Expect a string literal."""
    if isinstance(expr, str):
        return expr
    raise FormParseError(f"Expected {what} (string), got {expr}")


def sexpr_to_value(expr: SExpr) -> Any:
    """Convert an S-expression to a Python value.

    Keywords are preserved as ``Keyword`` values (self-denoting, distinct from
    strings) rather than lowered to a ``":name"`` string — a keyword value and a
    same-named string are different values. ``@name`` is an entity, ``nil`` is
    nil, and any other bare symbol is a symbol value.
    """
    if isinstance(expr, Symbol):
        if expr.name.startswith("@"):
            return entity(expr.name)
        if expr.name.lower() == "nil":
            return None
        return expr
    elif isinstance(expr, (str, int, bool)):
        return expr
    elif isinstance(expr, SList):
        return [sexpr_to_value(item) for item in expr]
    elif isinstance(expr, SMap):
        return GrueMap([(sexpr_to_value(k), sexpr_to_value(v)) for k, v in expr.pairs()])
    elif isinstance(expr, Keyword):
        return expr
    else:
        return expr


def parse_flags(expr: SExpr) -> list[str]:
    """Parse a flags list like (DOOR LOCKED OPENABLE)."""
    if not isinstance(expr, SList):
        raise FormParseError(f"Expected flags list, got {expr}")

    flags = []
    for item in expr:
        if isinstance(item, Symbol):
            flags.append(item.name)
        else:
            raise FormParseError(f"Expected flag symbol, got {item}")
    return flags


def parse_properties(expr: SExpr) -> dict[str, Any]:
    """Parse properties.

    Supports two formats:
    - New (Clojure-style): (:capacity 20 :strength 10)
    - Legacy: ((capacity 20) (strength 10))
    """
    if not isinstance(expr, SList):
        raise FormParseError(f"Expected properties list, got {expr}")

    props = {}
    items = list(expr.items)

    # Detect format: if first item is a Keyword, use new format
    if items and isinstance(items[0], Keyword):
        # New format: keyword-value pairs
        i = 0
        while i < len(items):
            if isinstance(items[i], Keyword):
                key = items[i].name
                if i + 1 >= len(items):
                    raise FormParseError(f"Missing value for property :{key}")
                value = sexpr_to_value(items[i + 1])
                props[key] = value
                i += 2
            else:
                i += 1
    else:
        # Legacy format: (key value) pairs
        for item in expr:
            if not isinstance(item, SList) or len(item) < 2:
                raise FormParseError(f"Expected (key value) property, got {item}")

            key = expect_symbol(item[0], "property key")
            value = sexpr_to_value(item[1])
            props[key] = value

    return props


def parse_rdesc(expr: SExpr, where: str) -> "str | dict[str, Any]":
    """Parse :rdesc into a single brief string or a variant->brief map.

    - "a brief..."                       -> str (single-variant brief)
    - (:open "..." :closed "...")        -> dict[str, str] (variant -> brief)
    """
    if isinstance(expr, str):
        return expr
    if isinstance(expr, SList):
        return parse_properties(expr)
    raise FormParseError(
        f'{where} :rdesc must be a string or a (:variant "brief" ...) map, got {expr}'
    )


def parse_context(expr: SExpr) -> list[tuple[str, Any]]:
    """Parse a context map like ``{:mechanism "push-bar" :note "auto-closing"}``.

    Keys are keywords; values are literal data (``victory``/``defeat`` contexts
    are static, so they are not evaluated).
    """
    if not isinstance(expr, SMap):
        raise FormParseError(f"Expected a context map {{:key value ...}}, got {expr}")

    context = []
    for key, value in expr.pairs():
        if not isinstance(key, Keyword):
            raise FormParseError(f"Context keys must be keywords, got {key}")
        context.append((key.name, sexpr_to_value(value)))

    return context


def parse_exits(expr: SExpr) -> list[GrueExit]:
    """Parse exits like ((in :to LOBBY :via DOOR) (north :to HALLWAY))."""
    if not isinstance(expr, SList):
        raise FormParseError(f"Expected exits list, got {expr}")

    exits = []
    for item in expr:
        if not isinstance(item, SList) or len(item) < 1:
            raise FormParseError(f"Expected exit form, got {item}")

        direction = expect_symbol(item[0], "exit direction")
        kwargs = parse_kwargs(list(item.items[1:]))

        # A message-only blocked exit (ZIL string/SORRY exit) carries a message
        # and no destination; :blocked and :to are mutually exclusive.
        if "blocked" in kwargs:
            if "to" in kwargs:
                raise FormParseError(
                    f"Exit {direction} cannot have both :to and :blocked"
                )
            exit = GrueExit(
                direction=direction,
                to=None,
                via=expect_symbol(kwargs["via"], "exit via") if "via" in kwargs else None,
                when=kwargs.get("when"),
                blocked=expect_string(kwargs["blocked"], "exit blocked message"),
            )
            exits.append(exit)
            continue

        if "to" not in kwargs:
            raise FormParseError(f"Exit {direction} missing :to destination")

        exit = GrueExit(
            direction=direction,
            to=expect_symbol(kwargs["to"], "exit destination"),
            via=expect_symbol(kwargs["via"], "exit via") if "via" in kwargs else None,
            when=kwargs.get("when"),
        )
        exits.append(exit)

    return exits


def parse_behaviors(
    expr: SExpr, world: "GrueWorld | None" = None
) -> list[GrueBehavior]:
    """Parse behaviors list: (:verb (fn (?params) body) ...) or (:verb fn-reference ...)

    The body can be any expression - not limited to (cond ...).
    Alternatively, a bare symbol can reference a function defined elsewhere.

    Example:
        :behaviors (
          :give (fn (?item)
            (if (held-by? ?item ?actor)
                (success)
                (blocked "You're not holding that.")))
          :take (fn () (success))
          :examine shared-examine)  ; reference to defn or entity-scoped function

    Shared behaviors can be defined with (def) and referenced by symbol:
        (def shared-behaviors '(:examine (fn () (success))))
        (object @foo :behaviors shared-behaviors)

    Auto-bound symbols (not specified in params):
        ?self  - The object whose behavior is invoked
        ?actor - Who is performing the action
    """
    # If expr is a symbol, resolve it from world.constants
    if isinstance(expr, Symbol) and world is not None:
        name = expr.name
        if name in world.constants:
            expr = world.constants[name]
            # Unwrap (quote ...) if present - def stores raw AST including quote
            if (
                isinstance(expr, SList)
                and len(expr) == 2
                and isinstance(expr[0], Symbol)
                and expr[0].name == "quote"
            ):
                expr = expr[1]
            # The constant value should be an SList (the behaviors list)
            if not isinstance(expr, SList):
                raise FormParseError(
                    f"Behavior reference '{name}' must be a quoted list, got {type(expr).__name__}"
                )
        else:
            raise FormParseError(f"Unknown behavior reference: {name}")

    if not isinstance(expr, SList):
        raise FormParseError(f"Expected behaviors list, got {expr}")

    behaviors = []
    items = list(expr.items)
    i = 0

    while i < len(items):
        item = items[i]

        if isinstance(item, Keyword):
            verb = item.name
            i += 1

            if i >= len(items):
                raise FormParseError(f"Missing function or (fn ...) after :{verb}")

            fn_expr = items[i]

            # Case 1: Bare symbol - reference to a function
            if isinstance(fn_expr, Symbol):
                # Store as a call to the referenced function with no args
                # The body is (fn-name) which will be resolved at runtime
                body_expr = SList([fn_expr])
                behavior = GrueBehavior(verb=verb, params=[], body=body_expr)
                behaviors.append(behavior)
                i += 1
                continue

            # Case 2: (fn ...) inline definition
            if not isinstance(fn_expr, SList) or len(fn_expr) < 1:
                raise FormParseError(
                    f"Expected (fn ...) or symbol after :{verb}, got {fn_expr}"
                )

            first = fn_expr[0]
            if not isinstance(first, Symbol) or first.name != "fn":
                raise FormParseError(
                    f"Expected 'fn' or symbol after :{verb}, got {first}"
                )

            # Parse (fn (?param1 ?param2) body)
            if len(fn_expr) < 3:
                raise FormParseError(f"Expected (fn (params) body) for :{verb}")

            params_expr = fn_expr[1]
            body_expr = fn_body(fn_expr.items[2:])

            # Parse parameter list (with optional type annotations)
            params: list[str] = []
            param_types: dict[str, str] = {}
            if isinstance(params_expr, SList):
                try:
                    params, param_types = parse_param_list(
                        params_expr,
                        require_question_mark=True,
                    )
                except ValueError as e:
                    raise FormParseError(f"In :{verb} params: {e}") from e

            # Store the body expression directly
            behavior = GrueBehavior(
                verb=verb,
                params=params,
                param_types=param_types,
                body=body_expr,
            )
            behaviors.append(behavior)
            i += 1
        else:
            i += 1  # Skip unknown items (e.g., comments)

    return behaviors


# === Form Handlers ===


@form("world")
def _parse_world(expr: SList, world: GrueWorld) -> None:
    """Parse (world :name "..." :description "..." :intro "..." :player @entity)."""
    kwargs = parse_kwargs(list(expr.items[1:]))

    if "name" in kwargs:
        world.name = expect_string(kwargs["name"], "world name")
    if "description" in kwargs:
        world.description = expect_string(kwargs["description"], "world description")
    if "intro" in kwargs:
        world.intro = expect_string(kwargs["intro"], "world intro")
    if "visual-style" in kwargs:
        # Keyword-map of static render-style hooks (:prompt, :palette, ...).
        vs_expr = kwargs["visual-style"]
        world.visual_style = parse_properties(vs_expr)
        # :swatches is a nested keyword-map (token -> hex). The generic property
        # parser flattens nested maps to lists, so parse it as a dict explicitly
        # (token name -> hex string). This single declaration drives both the
        # web chrome (CSS --game-* vars) and the art briefs (filfre).
        if isinstance(vs_expr, SList):
            raw = parse_kwargs(list(vs_expr.items))
            if "swatches" in raw:
                world.visual_style["swatches"] = parse_properties(raw["swatches"])
            # :kinds is a map of entity-kind -> per-kind style keyword-map
            # (e.g. (:room (:aspect-ratio "2:1" :prompt "...") :object (...))).
            # Two levels of nesting, so parse each kind's map explicitly.
            if "kinds" in raw and isinstance(raw["kinds"], SList):
                kind_kwargs = parse_kwargs(list(raw["kinds"].items))
                world.visual_style["kinds"] = {
                    kind: parse_properties(spec) for kind, spec in kind_kwargs.items()
                }
    if "player" in kwargs:
        world.player = expect_symbol(kwargs["player"], "world player")
    if "dark-message" in kwargs:
        world.dark_message = expect_string(kwargs["dark-message"], "world dark-message")
    if "start-events" in kwargs:
        se = kwargs["start-events"]
        if not isinstance(se, SList):
            raise FormParseError("world :start-events must be a list of event names")
        world.start_events = [expect_symbol(e, "start event") for e in se]


@form("room")
def _parse_room(expr: SList, world: GrueWorld) -> None:
    """Parse (room NAME :description "..." :flags (...) :exits (...)).

    Nested forms like (def ...) and (defn ...) can appear anywhere in the body
    (interleaved with keyword arguments) to define scoped bindings visible
    only within this room's behaviors.
    """
    if len(expr) < 2:
        raise FormParseError("room requires a name")

    name = expect_symbol(expr[1], "room name")
    room = GrueRoom(name=name)

    # Parse body - handles interleaved nested forms and kwargs
    nested_forms, kwargs = parse_entity_body(list(expr.items[2:]), f"room {name}")
    room.nested_forms = nested_forms

    if "description" in kwargs:
        # description can be string or (fn () ...) - store as-is
        room.description = kwargs["description"]
    if "ldesc" in kwargs:
        # ldesc can be string or (fn () ...) - store as-is
        room.ldesc = kwargs["ldesc"]
    if "flags" in kwargs:
        room.flags = parse_flags(kwargs["flags"])
    if "exits" in kwargs:
        room.exits = parse_exits(kwargs["exits"])
    if "properties" in kwargs:
        room.properties = parse_properties(kwargs["properties"])
    if "behaviors" in kwargs:
        room.behaviors = parse_behaviors(kwargs["behaviors"], world)
    if "visible" in kwargs:
        # Parse :visible (@obj1 @obj2 ...) - list of objects visible in this room
        visible_expr = kwargs["visible"]
        if isinstance(visible_expr, SList):
            room.visible = [
                expect_symbol(item, "visible item") for item in visible_expr
            ]
        else:
            raise FormParseError(
                f"room :visible must be a list, got {type(visible_expr)}"
            )
    if "render" in kwargs:
        # :render selector (variant token string or (fn () ...)); stored as-is
        room.render = kwargs["render"]
    if "rdesc" in kwargs:
        room.rdesc = parse_rdesc(kwargs["rdesc"], f"room {name}")

    world.rooms[room.name] = room


@form("object")
def _parse_object(expr: SList, world: GrueWorld) -> None:
    """Parse (object NAME :description "..." :location LOC :flags (...) :behaviors (...)).

    Nested forms like (def ...) and (defn ...) can appear anywhere in the body
    (interleaved with keyword arguments) to define scoped bindings visible
    only within this object's behaviors.
    """
    if len(expr) < 2:
        raise FormParseError("object requires a name")

    name = expect_symbol(expr[1], "object name")
    obj = GrueObject(name=name)

    # Parse body - handles interleaved nested forms and kwargs
    nested_forms, kwargs = parse_entity_body(list(expr.items[2:]), f"object {name}")
    obj.nested_forms = nested_forms

    if "description" in kwargs:
        # description can be string or (fn () ...) - store as-is
        obj.description = kwargs["description"]
    if "ldesc" in kwargs:
        # ldesc can be string or (fn () ...) - store as-is
        obj.ldesc = kwargs["ldesc"]
    if "location" in kwargs:
        loc = expect_symbol(kwargs["location"], "object location")
        obj.location = None if loc == "nil" else loc
    if "flags" in kwargs:
        obj.flags = parse_flags(kwargs["flags"])
    if "properties" in kwargs:
        obj.properties = parse_properties(kwargs["properties"])
    if "behaviors" in kwargs:
        obj.behaviors = parse_behaviors(kwargs["behaviors"], world)
    if "render" in kwargs:
        # :render selector (variant token string or (fn () ...)); stored as-is
        obj.render = kwargs["render"]
    if "rdesc" in kwargs:
        obj.rdesc = parse_rdesc(kwargs["rdesc"], f"object {name}")

    world.objects[obj.name] = obj


@form("victory")
def _parse_victory(expr: SList, world: GrueWorld) -> None:
    """Parse (victory :when EXPR :context (...))."""
    kwargs = parse_kwargs(list(expr.items[1:]))

    if "when" not in kwargs:
        raise FormParseError("victory requires :when condition")

    context: list[tuple[str, Any]] = []
    if "context" in kwargs:
        context = parse_context(kwargs["context"])

    world.victory = GrueVictory(when=kwargs["when"], context=context)


@form("defeat")
def _parse_defeat(expr: SList, world: GrueWorld) -> None:
    """Parse (defeat NAME :when EXPR :context (...))."""
    if len(expr) < 2:
        raise FormParseError("defeat requires a name")

    name = expect_symbol(expr[1], "defeat name")
    kwargs = parse_kwargs(list(expr.items[2:]))

    if "when" not in kwargs:
        raise FormParseError("defeat requires :when condition")

    context: list[tuple[str, Any]] = []
    if "context" in kwargs:
        context = parse_context(kwargs["context"])

    defeat = GrueDefeat(name=name, when=kwargs["when"], context=context)
    world.defeat[defeat.name] = defeat


@form("event")
def _parse_event(expr: SList, world: GrueWorld) -> None:
    """Parse (event NAME :location ROOM :on-turn BODY).

    Turn-based event handlers that run once per turn when queued.
    The body is evaluated at runtime like a behavior.

    Example:
        (event hacker-helps
          :location @terminal-room   ; Only fires when player is here
          :on-turn (cond
            ((= (:help-stage @hacker) 1)
              (effects (set @hacker :help-stage 2) (success :context {:stage 2})))
            (true
              (effects (dequeue @hacker-helps) (success)))))

    With scoped definitions:
        (event compulsion
          (def page1-desc "...")
          :location @terminal-room
          :on-turn (condp = (:comp-cnt @hacker)
            0 (success :context {:description page1-desc})
            ...))
    """
    if len(expr) < 2:
        raise FormParseError("event requires a name")

    name = expect_symbol(expr[1], "event name")
    nested_forms, kwargs = parse_entity_body(list(expr.items[2:]), "event")

    if "on-turn" not in kwargs:
        raise FormParseError(f"event {name} requires :on-turn handler")

    # Parse optional location constraint
    location: str | None = None
    if "location" in kwargs:
        loc_expr = kwargs["location"]
        location = expect_symbol(loc_expr, "event location")

    # Store the body expression directly (evaluated at runtime)
    body = kwargs["on-turn"]

    # Optional beat-render catalog: a (:tag "brief" ...) map. Each emission in
    # the body selects a beat via (success :render :tag ...); the catalog keys
    # are the enumerable beat set (key = <event>-<tag>).
    rdesc = None
    if "rdesc" in kwargs:
        rdesc = parse_rdesc(kwargs["rdesc"], f"event {name}")

    event = GrueEvent(
        name=name, location=location, body=body, nested_forms=nested_forms, rdesc=rdesc
    )
    world.events[event.name] = event


@form("default")
def _parse_default(expr: SList, world: GrueWorld) -> None:
    """Parse (default VERB BODY).

    Defines a default behavior for a verb that applies when an object
    doesn't define its own behavior for that verb.

    Example:
        (default take (cond
          ((not (has-flag ?self TAKEBIT)) (blocked "You can't take that."))
          (true (effects (move ?self ?actor) (success)))))
    """
    if not isinstance(expr, SList) or len(expr) < 3:
        raise FormParseError(f"Expected (default VERB BODY), got {expr}")

    verb = expect_symbol(expr[1], "default verb")
    body = expr[2]

    behavior = GrueBehavior(verb=verb, body=body)
    world.defaults[behavior.verb] = behavior


# Skip-able forms (handled elsewhere or ignored)
@form("test")
def _skip_test(expr: SList, world: GrueWorld) -> None:
    """Skip test forms (handled by test_dsl module)."""
    pass


def read_defn(expr: SList) -> GrueFunction:
    """Read ``(defn name (params) body...)`` or ``(defn name "docstring" (params) body...)``.

    The one reader for a ``defn``, at top level and inside a room, object or
    event (entity scope). It supports:
    - (defn name (params) body)                    - single body expression
    - (defn name (params) "docstring" body)        - Scheme-style docstring in body
    - (defn name "docstring" (params) body)        - Clojure-style docstring before params
    - (defn name (params) body1 body2 ...)         - multiple body expressions

    A leading docstring is stripped; several body forms are an implicit
    ``(do ...)`` (``fn_body``), so no form is ever dropped.
    """
    if len(expr) < 4:
        raise FormParseError(
            f"'defn' expects at least 3 arguments, got {len(expr) - 1}"
        )

    name_expr = expr[1]
    if not isinstance(name_expr, Symbol):
        raise FormParseError(f"'defn' name must be a symbol, got: {name_expr}")
    name = name_expr.name

    # Determine where params and body start
    # Check if expr[2] is a string (Clojure-style docstring before params)
    if isinstance(expr[2], str):
        # (defn name "docstring" (params) body...)
        params_expr = expr[3]
        body_exprs = list(expr.items[4:])
    else:
        # (defn name (params) body...)
        params_expr = expr[2]
        body_exprs = list(expr.items[3:])

    if not isinstance(params_expr, SList):
        raise FormParseError(f"'defn' params must be a list, got: {params_expr}")
    try:
        params, _param_types = parse_param_list(params_expr)
    except ValueError as e:
        raise FormParseError(f"In 'defn {name}' params: {e}") from e

    # Strip leading docstring from body if present (Scheme-style)
    if body_exprs and isinstance(body_exprs[0], str):
        body_exprs = body_exprs[1:]

    if not body_exprs:
        raise FormParseError("'defn' requires at least one body expression")

    return GrueFunction(name=name, params=params, body=fn_body(body_exprs))


def read_def(expr: SList) -> tuple[str, SExpr]:
    """Read ``(def name value)`` into ``(name, unevaluated value)``.

    The one reader for a ``def``, at top level and in entity scope.
    """
    if len(expr) != 3:
        raise FormParseError(
            f"'def' expects 2 arguments (name, value), got {len(expr) - 1}"
        )

    name_expr = expr[1]
    if not isinstance(name_expr, Symbol):
        raise FormParseError(f"'def' name must be a symbol, got: {name_expr}")
    return name_expr.name, expr[2]


@form("defn")
def _parse_defn(expr: SList, world: GrueWorld) -> None:
    """Parse a top-level ``(defn ...)`` (see ``read_defn``)."""
    fn = read_defn(expr)
    world.functions[fn.name] = fn
    world.definitions.append(("defn", fn.name))


@form("def")
def _parse_def(expr: SList, world: GrueWorld) -> None:
    """Parse (def name value) and store in world.constants.

    The value is stored here as an unevaluated S-expression. The runtime
    evaluates each constant exactly once, at load, in definition order (see
    ``world.definitions`` and ``GrueRuntime._init_definitions``).
    """
    name, value = read_def(expr)
    world.constants[name] = value
    world.definitions.append(("def", name))


# === Form Dispatcher ===


class FormDispatcher:
    """Dispatch S-expression forms to their handlers."""

    def __init__(self, strict: bool = True):
        """Initialize dispatcher.

        Args:
            strict: If True, raise on unknown forms. If False, skip them.
        """
        self.strict = strict

    def dispatch(self, expr: SExpr, world: GrueWorld) -> None:
        """Dispatch a single top-level form to its handler."""
        if not isinstance(expr, SList) or len(expr) == 0:
            raise FormParseError(f"Expected top-level form, got {expr}")

        form_sym = expr[0]
        if not isinstance(form_sym, Symbol):
            raise FormParseError(f"Expected form name, got {form_sym}")

        name = form_sym.name.lower()
        handler = get_form_handler(name)

        if handler is None:
            if self.strict:
                raise FormParseError(f"Unknown top-level form: {name}")
            return  # Skip in non-strict mode

        handler(expr, world)

    def dispatch_all(self, exprs: list[SExpr], world: GrueWorld) -> None:
        """Dispatch multiple top-level forms."""
        for expr in exprs:
            self.dispatch(expr, world)
