"""Run against the built wheel: the four functions, as text, over the shared conformance files.

    python -m pytest bindings/python/tests      (with the wheel installed)

The Rust tests already hold the core to the same files; this proves the wheel itself loads and
passes text through unchanged, including non-ASCII text and refusals.
"""

import json
from pathlib import Path

import crapless_core as core

CONFORMANCE = Path(__file__).resolve().parents[3] / "conformance"


def canon(value: object) -> str:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=True)


def test_every_golden_trace_matches() -> None:
    traces = sorted((CONFORMANCE / "traces").glob("*.json"))
    assert len(traces) == 13
    for path in traces:
        trace = json.loads(path.read_text())
        state = core.new_game_json(canon(trace["settings"]))
        steps = 0
        for step in trace["steps"]:
            out = json.loads(core.apply_json(state, canon(step["action"])))
            where = f"{path.name}: {step['action']}"
            if step["result"] == "accepted":
                assert out["ok"] is True, where
                assert out["events"] == step["events"], where
                shown = {k: v for k, v in out["state"].items() if k != "settings"}
                assert shown == step["state"], where
                state = canon(out["state"])
            else:
                assert out["ok"] is False and out["code"] == step["code"], where
            steps += 1
        assert steps == len(trace["steps"]) > 0


def test_malformed_input_is_a_refusal_not_an_exception() -> None:
    for text in ["", "{", "[]", "null", '{"a":1,"a":2}', "\ud800".encode("utf-8", "surrogatepass").decode("latin-1")]:
        for out in (core.new_game_json(text), core.apply_json(text, text)):
            assert json.loads(out)["ok"] is False


def test_the_two_spot_functions() -> None:
    first = next(iter(sorted((CONFORMANCE / "traces").glob("*.json"))))
    settings = json.loads(first.read_text())["settings"]
    state = canon(json.loads(core.apply_json(core.new_game_json(canon(settings)), '{"player":"ana","type":"join"}'))["state"])
    assert core.smallest_bet_json(state, "ana") == str(settings["min_bet"])
    options = json.loads(core.spot_options_json(state, "ana", '{"kind":"pass","number":null}'))
    assert options["ok"] is True and options["options"]["low"] == settings["min_bet"]
    assert json.loads(core.spot_options_json(state, "nobody", '{"kind":"pass","number":null}'))["code"] == "not_seated"
