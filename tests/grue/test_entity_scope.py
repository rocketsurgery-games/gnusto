"""Entity-scoped ``def``/``defn`` (inside a room, object or event) are read with
the same rules as top-level ones (docs/grue-semantics.md section 2): a
multi-form body is an implicit ``do``, a docstring is dropped, and a malformed
scoped form is a load error, never silently skipped (gnusto-17dd)."""

import pytest

from grue import GrueParseError, GrueRuntime, parse_grue

WORLD = """
(world :player @player)
(room @hall :description "A hall." :properties (:lit true))
(object @player :location @hall :properties (:person true))
%s
"""


def runtime_with(entity_form: str) -> GrueRuntime:
    return GrueRuntime(parse_grue(WORLD % entity_form))


def test_multi_form_scoped_defn_is_an_implicit_do():
    rt = runtime_with(
        """
        (object @box :location @hall
          (defn poke (?n) (+ ?n 1) (* ?n 10))
          :properties (:takeable true :hits 0)
          :behaviors (:poke (fn () (effects (set @box :hits (poke 4)) (success)))))
        """
    )
    # (do (+ ?n 1) (* ?n 10)) is the last form's value, and the body ran in full.
    rt.do("@box", "poke")
    assert rt.get_object_property("@box", "hits") == 40


def test_scoped_defn_with_docstring_before_params():
    rt = runtime_with(
        """
        (object @box :location @hall
          (defn poke "Documented." (?n) (+ ?n 1))
          :properties (:hits 0)
          :behaviors (:poke (fn () (effects (set @box :hits (poke 4)) (success)))))
        """
    )
    rt.do("@box", "poke")
    assert rt.get_object_property("@box", "hits") == 5


@pytest.mark.parametrize(
    "form",
    [
        "(defn poke)",  # no params, no body
        "(defn poke (?n))",  # no body
        '(defn poke (?n) "only a docstring")',  # no body after the docstring
        "(defn 5 (?n) ?n)",  # name is not a symbol
        "(defn poke ?n ?n)",  # params are not a list
        "(defn poke (5) 1)",  # a parameter is not a symbol
        "(def x)",  # missing value
        "(def x 1 2)",  # extra value
        "(def 5 1)",  # name is not a symbol
    ],
)
@pytest.mark.parametrize(
    "entity",
    [
        '(object @box :location @hall {form} :properties (:takeable true))',
        '(room @attic :description "An attic." {form})',
        "(event tick {form} :on-turn (effects (success)))",
    ],
    ids=["object", "room", "event"],
)
def test_malformed_scoped_form_is_a_load_error(entity, form):
    with pytest.raises(GrueParseError):
        parse_grue(WORLD % entity.format(form=form))
