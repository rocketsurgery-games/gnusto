"""``moves`` counts player actions; describing is pure; a nameless test is an error.

docs/grue-semantics.md section 7 (``moves``) and section 6 (describing). One
``do`` or ``go`` that succeeds is one move, however many behaviors, redirects or
events ran inside it.
"""

import pytest

from grue import GrueRuntime, parse_grue
import grue.test.dsl as dsl

WORLD = """
(world :player @me)

(room @hall :description "Hall" :ldesc "A plain hall."
  :properties (:lit true)
  :exits ((north :to @attic) (east :to @vault :via @door) (south :to @sunroom))
  :behaviors (:before-action (fn (?verb ?target) (success))))
(room @attic :description "Attic" :properties (:lit true)
  :exits ((south :to @hall))
  :behaviors (:on-enter (fn (?from) (effects (narrate "Dust.") (success)))))
(room @vault :description "Vault" :properties (:lit true) :exits ((west :to @hall)))
(room @sunroom :description "Sunroom" :properties (:lit true)
  :behaviors (:describe (fn ()
    (effects (inc @me :score 5) (success :context {:description "Bright!"})))))

(object @me :location @hall :properties (:score 0 :moves 0))
(object @door :location @hall
  :behaviors (:through (fn (?dest ?from) (success))
              :open (fn () (effects (set @door :open true) (success "Opened."))))
  :properties (:open false))
(object @key :location @hall :description "a brass key"
  :behaviors (:take (fn () (effects (move @key @me) (success "Taken.")))
              :examine (fn () (success "A brass key."))))
(object @rock :location @hall
  :behaviors (:poke (fn () (redirect @key :examine))
              :nudge (fn () (blocked "No."))
              :nothing (fn () (default)))
  :properties (:tag :heavy))
(object @lamp :location @hall
  :description "a lamp"
  :behaviors (:describe (fn ()
    (effects (inc @me :score 1) (success :context {:description "A lit lamp."})))))

(event ticker :on-turn (effects (inc @me :score 100) (success)))
"""


@pytest.fixture
def rt():
    return GrueRuntime(parse_grue(WORLD))


def moves(rt) -> int:
    return rt.state.objects["@me"].properties["moves"]


def test_a_do_is_one_move(rt):
    assert rt.do("@key", "take").outcome == "success"
    assert moves(rt) == 1


def test_a_go_is_one_move_even_through_before_action_and_on_enter(rt):
    # The hall's :before-action succeeds, the move happens, the attic's
    # :on-enter succeeds: three successes, one action.
    assert rt.do("@me", "go", "north").outcome == "success"
    assert moves(rt) == 1


def test_a_go_through_a_barrier_is_one_move(rt):
    rt.do("@door", "open")
    assert moves(rt) == 1
    assert rt.do("@me", "go", "east").outcome == "success"
    assert moves(rt) == 2


def test_a_redirect_is_one_move(rt):
    assert rt.do("@rock", "poke").outcome == "success"
    assert moves(rt) == 1


def test_an_action_that_does_not_succeed_is_no_move(rt):
    assert rt.do("@rock", "nudge").outcome == "blocked"
    assert rt.do("@me", "go", "west").outcome == "blocked"
    assert rt.do("@key", "no-such-verb").outcome == "blocked"
    assert moves(rt) == 0


def test_an_events_success_is_no_move(rt):
    rt.state.queues["ticker"] = None
    results = rt.process_events()
    assert [r.outcome for r in results] == ["success"]
    assert rt.state.objects["@me"].properties["score"] == 100
    assert moves(rt) == 0


def test_moves_counts_each_action_of_a_sequence(rt):
    rt.do("@key", "take")
    rt.do("@me", "go", "north")
    rt.do("@me", "go", "south")
    assert moves(rt) == 3


def test_describing_a_room_is_pure(rt):
    before = rt.state.copy()
    assert rt.get_room_description("@sunroom") == "Bright!"
    assert rt.state.objects["@me"].properties == before.objects["@me"].properties


def test_describing_an_object_is_pure(rt):
    assert rt.get_object_fdesc("@lamp") == "A lit lamp."
    props = rt.state.objects["@me"].properties
    assert props["score"] == 0 and props["moves"] == 0


def test_entering_a_room_with_describe_is_one_move(rt):
    assert rt.do("@me", "go", "south").outcome == "success"
    assert moves(rt) == 1
    assert rt.state.objects["@me"].properties["score"] == 0


# --- a nameless (test) inside a (test-group) is a test error ----------------------


def test_a_nameless_test_in_a_group_is_a_test_error():
    suite = """
    (test-group "g"
      (test)
      (test "fine" (do @key :take) (assert (held? @key))))
    (test)
    """
    results = dsl.TestRunner(parse_grue(WORLD)).run_suite(suite)
    by_name = {r.name: r for r in results}
    assert len(results) == 3
    bad = by_name["g / <invalid>"]
    assert not bad.passed and bad.error == "Test form too short"
    assert by_name["g / fine"].passed
    assert by_name["<invalid>"].error == "Test form too short"
