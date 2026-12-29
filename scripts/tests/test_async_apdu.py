# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 RS-Key contributors
"""Black-box checks for the sample client, independent of the card."""

from pathlib import Path

import pytest


@pytest.fixture
def client(monkeypatch):
    monkeypatch.syspath_prepend(str(Path(__file__).resolve().parents[2] / "tests"))
    import async_apdu

    return async_apdu


def transcript(steps):
    def exchange(raw):
        request, response = steps.pop(0)
        assert raw == bytes.fromhex(request)
        if isinstance(response, Exception):
            raise response
        return bytes.fromhex(response)

    return exchange


SELECT = "00a4040006d27600012401"
PROBE = "a07b01000400f1000000"
VERSION = "00f1000000"
CAP = "524b0101010bf60bf40c00003213889000"
OWNER = "5210" * 8
START = [("a07b0101070005" + VERSION + "00", OWNER + "9000")]
RUN = "a07b010210" + OWNER + "00"
POLL = "a07b010312" + OWNER + "000000"
CANCEL = "a07b010412" + OWNER + "000000"


@pytest.mark.parametrize("old", ["", "6d00", "6e00"])
def test_probe_before_blocking_fallback(client, old):
    steps = [(SELECT, "9000"), (PROBE, old), (VERSION, "0508009000")]
    assert client.read_version(transcript(steps)) == (False, bytes.fromhex("050800"))
    assert not steps


def test_empty_pcsc_probe_needs_a_new_selection(client):
    steps = [(SELECT, "9000"), (PROBE, ConnectionError())]
    with pytest.raises(client.ProbeLost):
        client.read_version(transcript(steps), probe_error=ConnectionError)
    assert not steps
    fresh = [(SELECT, "9000"), (VERSION, "0508009000")]
    assert client.read_version(transcript(fresh), blocking=True) == (False, bytes.fromhex("050800"))
    assert not fresh


def test_lost_receipt_must_not_look_like_a_lost_probe(client):
    steps = [(SELECT, "9000"), (PROBE, CAP), *START, (RUN, ConnectionError())]
    with pytest.raises(ConnectionError):
        client.read_version(transcript(steps), probe_error=ConnectionError)
    assert not steps


def test_progress_does_not_repeat_the_command(client):
    steps = [(SELECT, "9000"), (PROBE, CAP), *START, (RUN, "01009000"),
             (POLL, "01009000"), (POLL, "1004000505089000"),
             ("a07b010312" + OWNER + "000200", "100000050090009000")]
    assert client.read_version(transcript(steps)) == (True, bytes.fromhex("050800"))
    assert not steps


@pytest.mark.parametrize("failure", [OSError(), "6985", "", "01019000"])
def test_ambiguous_receipt_is_never_replayed(client, failure):
    steps = [(SELECT, "9000"), (PROBE, CAP), *START, (RUN, failure)]
    with pytest.raises((client.ProtocolError, OSError)):
        client.read_version(transcript(steps))
    assert not steps


def test_cancel_is_a_request_until_the_terminal_reply(client):
    steps = [(POLL, "03019000"), (CANCEL, "01029000"), (POLL, "1300000269829000")]
    assert client.finish(transcript(steps), bytes.fromhex(OWNER),
                         on_prompt=lambda state: state == 3, interval=0) == (19, bytes.fromhex("6982"))
    assert not steps


@pytest.mark.parametrize("last", ["100000020090009000", "10000004009000", "02019000",
                                  "110000030090009000", "100000030090009001"])
def test_partial_results_require_a_consistent_final_fragment(client, last):
    steps = [(POLL, "10040003059000"), ("a07b010312" + OWNER + "000100", last)]
    with pytest.raises(client.ProtocolError):
        client.finish(transcript(steps), bytes.fromhex(OWNER), interval=0)
    assert not steps


@pytest.mark.parametrize("interval", [0, 0.05, 0.2])
def test_waits_observe_the_advertised_interval_and_host_deadline(client, monkeypatch, interval):
    class Clock:
        now = 0

        def monotonic(self):
            return self.now

        def sleep(self, seconds):
            assert seconds > 0
            self.now += seconds

    clock = Clock()
    monkeypatch.setattr(client, "time", clock)
    steps = [(POLL, "01009000")] * (1 if interval > 0.05 else 2)
    with pytest.raises(client.ProtocolError, match="deadline expired after execution"):
        client.finish(transcript(steps), bytes.fromhex(OWNER), interval=interval, timeout=0.075)
    assert not steps
    assert clock.now == pytest.approx(0.075)
