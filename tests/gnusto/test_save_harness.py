"""The gnusto harness's save/load paths over the lossless save format
(gnusto-24cf): the /save and /load slash commands and the web socket's
save/load messages, with the agent's turn history and summaries."""

import json
import types
from pathlib import Path

import pytest
from starlette.testclient import TestClient

import gnusto.web as web
from gnusto.agent import GameSession, TurnRecord
from gnusto.commands import handle_command
from gnusto.knowledge import KnowledgeGraph
from grue import GrueRuntime
from grue.parser import load_grue
from grue.repl import ReplEvaluator
from grue.save import render_save

GAME = "games/testgame/"
TURNS = [
    TurnRecord(
        room="@cell",
        player_command='take the "brass" key\nthen unlock',
        actions=["take @key", "unlock @cell-door"],
        results=["Done.", "Blocked: ; (no key)"],
        narrative="You \u2603 pick it up.\n\nThe lock clicks.",
    )
]
SUMMARIES = ["You woke in a cell."]


@pytest.fixture(autouse=True)
def _isolated_home(tmp_path, monkeypatch):
    monkeypatch.setattr(Path, "home", classmethod(lambda cls: tmp_path))


def _session() -> GameSession:
    runtime = GrueRuntime(load_grue(GAME))
    session = GameSession.__new__(GameSession)
    session.runtime = runtime
    session.evaluator = ReplEvaluator(runtime)
    session.turn_history = list(TURNS)
    session.summaries = list(SUMMARIES)
    session.knowledge = KnowledgeGraph()
    return session


def _play(session: GameSession) -> None:
    for line in ["(do @key :take)", "(do @cell-door :unlock)", "(go north)"]:
        from grue.sexpr import parse

        session.evaluator.eval(parse(line))


def test_slash_save_then_load_restores_state_history_and_summaries():
    session = _session()
    _play(session)
    before = render_save(session.runtime)
    out = handle_command("/save slot1", session)
    assert "saved" in out.blocks[0].text.lower()

    fresh = _session()
    fresh.turn_history, fresh.summaries = [], []
    assert render_save(fresh.runtime) != before
    out = handle_command("/load slot1", fresh)
    assert "Game loaded (1 turns, 1 summaries)" in out.blocks[0].text
    assert render_save(fresh.runtime) == before
    assert fresh.turn_history == TURNS
    assert fresh.summaries == SUMMARIES


def test_slash_saves_lists_the_slot_and_load_of_a_missing_slot_reports_it():
    session = _session()
    handle_command("/save slot1", session)
    assert "slot1" in handle_command("/saves", session).blocks[0].text
    assert "No save found" in handle_command("/load nope", session).blocks[0].text


def test_slash_load_of_a_corrupt_save_reports_an_error_and_keeps_the_game():
    session = _session()
    handle_command("/save slot1", session)
    path = next((Path.home() / ".gnusto" / "saves").rglob("slot1.save.grue"))
    path.write_text('(save :version 1 :game "Test Game")')
    _play(session)
    before = render_save(session.runtime)
    block = handle_command("/load slot1", session).blocks[0]
    assert block.level == "error" and "version" in block.text
    assert render_save(session.runtime) == before


@pytest.fixture
def client(tmp_path):
    fake_webui = tmp_path / "dist"
    fake_webui.mkdir()
    (fake_webui / "index.html").write_text("<html></html>")
    old = web.WEBUI_DIR
    web.WEBUI_DIR = fake_webui
    try:
        yield TestClient(web.create_app(GAME))
    finally:
        web.WEBUI_DIR = old


def _until(ws, wanted: str) -> dict:
    for _ in range(50):
        msg = json.loads(ws.receive_text())
        if msg.get("type") == wanted:
            return msg
    raise AssertionError(f"no {wanted} message")


def test_web_save_list_and_load_round_trip(client):
    with client.websocket_connect("/ws") as ws:
        ws.send_text(json.dumps({"type": "save", "slot": "web1"}))
        assert _until(ws, "save-result")["success"] is True
        ws.send_text(json.dumps({"type": "list-saves"}))
        slots = [s["slot"] for s in _until(ws, "saves-list")["saves"]]
        assert slots == ["web1"]
        ws.send_text(json.dumps({"type": "load", "slot": "web1"}))
        assert _until(ws, "load-result")["success"] is True
