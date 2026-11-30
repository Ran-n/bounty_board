#!/usr/bin/env python3
"""
Authors: Ran# <ran.hash@proton.me>
Created: 2026/11/02 08:20:21.771653
Revised: 2026/11/15 00:18:08.640023

The bounded retry of reads that failed for a moment, and the URLs it logs.
"""

import logging
import threading
import time

import httpx
import pytest
import respx
from hypothesis import given
from hypothesis import strategies as st

from bounty_board.adapters import http_retry
from bounty_board.adapters.http_errors import safe_url

URL = "https://example.test/page"


@pytest.fixture
def client():
    with httpx.Client() as c:
        yield c


@respx.mock
def test_a_first_try_that_works_is_not_repeated(client, pauses):
    route = respx.get(URL).respond(200, text="ok")
    assert http_retry.send(client, "GET", URL).text == "ok"
    assert route.call_count == 1 and pauses == []


@pytest.mark.parametrize("status", [429, 502, 503, 504])
@respx.mock
def test_transient_statuses_are_tried_again(client, pauses, status):
    route = respx.get(URL).mock(side_effect=[httpx.Response(status), httpx.Response(200, text="ok")])
    assert http_retry.send(client, "GET", URL).text == "ok"
    assert route.call_count == 2 and pauses == [http_retry.BACKOFF_S]


@pytest.mark.parametrize("error", [httpx.ConnectError("down"), httpx.ConnectTimeout("slow"), httpx.ReadTimeout("slow")])
@respx.mock
def test_connection_errors_and_timeouts_are_tried_again(client, error):
    route = respx.get(URL).mock(side_effect=[error, httpx.Response(200, text="ok")])
    assert http_retry.send(client, "GET", URL).text == "ok"
    assert route.call_count == 2


@pytest.mark.parametrize("status", [400, 401, 403, 404, 500, 501])
@respx.mock
def test_other_statuses_are_final_at_once(client, pauses, status):
    route = respx.get(URL).respond(status)
    assert http_retry.send(client, "GET", URL).status_code == status
    assert route.call_count == 1 and pauses == []


@respx.mock
def test_the_pauses_double(client, pauses):
    respx.get(URL).respond(503)
    assert http_retry.send(client, "GET", URL).status_code == 503
    assert pauses == [http_retry.BACKOFF_S, 2 * http_retry.BACKOFF_S]


@respx.mock
def test_after_the_last_try_the_last_response_is_returned(client):
    route = respx.get(URL).respond(502)
    assert http_retry.send(client, "GET", URL).status_code == 502
    assert route.call_count == http_retry.ATTEMPTS


@respx.mock
def test_after_the_last_try_the_last_error_is_raised(client):
    route = respx.get(URL).mock(side_effect=httpx.ConnectError("down"))
    with pytest.raises(httpx.ConnectError):
        http_retry.send(client, "GET", URL)
    assert route.call_count == http_retry.ATTEMPTS


@respx.mock
def test_other_errors_are_not_tried_again(client):
    route = respx.get(URL).mock(side_effect=httpx.DecodingError("bad"))
    with pytest.raises(httpx.DecodingError):
        http_retry.send(client, "GET", URL)
    assert route.call_count == 1


@pytest.mark.regression
@pytest.mark.parametrize("method", ["POST", "DELETE", "PUT", "PATCH"])
@respx.mock
def test_a_write_is_sent_once(client, pauses, method):
    """Reads were single-shot; the helper must not turn writes into retried ones: a write that failed after
    reaching the server may have happened."""
    route = respx.route(method=method).respond(503)
    assert http_retry.send(client, method, URL).status_code == 503
    assert route.call_count == 1 and pauses == []


@respx.mock
def test_a_write_that_times_out_raises_at_once(client):
    route = respx.post(URL).mock(side_effect=httpx.ReadTimeout("slow"))
    with pytest.raises(httpx.ReadTimeout):
        http_retry.send(client, "POST", URL)
    assert route.call_count == 1


@respx.mock
def test_retry_after_is_honoured(client, pauses):
    respx.get(URL).mock(side_effect=[httpx.Response(429, headers={"Retry-After": "4"}), httpx.Response(200, text="ok")])
    http_retry.send(client, "GET", URL)
    assert pauses == [4.0]


@respx.mock
def test_retry_after_is_capped(client, pauses):
    respx.get(URL).mock(
        side_effect=[httpx.Response(429, headers={"Retry-After": "3600"}), httpx.Response(200, text="ok")]
    )
    http_retry.send(client, "GET", URL)
    assert pauses == [http_retry.MAX_WAIT_S]


@pytest.mark.parametrize("value", ["Wed, 21 Oct 2026 07:28:00 GMT", "soon", "nan", "-5", ""])
@respx.mock
def test_an_unusable_retry_after_falls_back_to_the_backoff(client, pauses, value):
    respx.get(URL).mock(side_effect=[httpx.Response(429, headers={"Retry-After": value}), httpx.Response(200)])
    http_retry.send(client, "GET", URL)
    assert pauses == [http_retry.BACKOFF_S]


@respx.mock
def test_retry_after_only_counts_for_429(client, pauses):
    respx.get(URL).mock(side_effect=[httpx.Response(503, headers={"Retry-After": "7"}), httpx.Response(200)])
    http_retry.send(client, "GET", URL)
    assert pauses == [http_retry.BACKOFF_S]


@respx.mock
def test_a_retry_is_logged_without_the_query(client, caplog):
    respx.get(URL).mock(side_effect=[httpx.Response(503), httpx.Response(200)])
    with caplog.at_level(logging.INFO, "bounty_board.adapters.http_retry"):
        http_retry.send(client, "GET", f"{URL}?current_lat=42.2&current_lng=-8.7")
    assert [r.levelno for r in caplog.records] == [logging.INFO]
    assert URL in caplog.text and "42.2" not in caplog.text and "-8.7" not in caplog.text


@pytest.mark.parametrize(
    ("url", "shown"),
    [
        (URL, URL),
        (f"{URL}?a=1", f"{URL}?…"),
        (f"{URL}#top", f"{URL}?…"),
        ("https://example.test/x?current_lat=1&current_lng=2#f", "https://example.test/x?…"),
    ],
)
def test_safe_url_drops_the_query_and_fragment(url, shown):
    assert safe_url(url) == shown


@given(st.text(alphabet=st.characters(categories=["Ll", "Nd"]), min_size=1, max_size=20))
def test_safe_url_never_shows_a_query_value(secret):
    shown = safe_url(f"https://example.test/path?q={secret}&x={secret}")
    assert "q=" not in shown and "x=" not in shown and shown.startswith("https://example.test/path")


REAL_PAUSE = http_retry._pause
"""The pause itself, before the adapters' autouse fixture swaps in one that only records."""


def test_a_pause_waits_for_the_seconds_asked(monkeypatch):
    waited: list[float] = []
    monkeypatch.setattr(http_retry.stopping, "wait", lambda seconds: waited.append(seconds) or False)
    REAL_PAUSE(1.5)
    assert waited == [1.5]


@pytest.mark.regression
def test_a_pause_ends_at_once_when_the_retries_are_stopped():
    """The pause was a plain sleep (up to 20 s with Retry-After): lookups kept running past the scheduler's stop."""
    waiting = threading.Thread(target=REAL_PAUSE, args=(30.0,), daemon=True)
    started = time.monotonic()
    waiting.start()
    http_retry.stop_retries()
    waiting.join(5)
    assert not waiting.is_alive() and time.monotonic() - started < 5


@pytest.mark.regression
@respx.mock
def test_a_read_is_not_tried_again_once_the_retries_are_stopped(client, pauses):
    """Stopping during the wait between tries: the wait returns, but the read gives up with the last answer."""
    route = respx.get(URL).respond(503)
    pauses.clear()
    http_retry.stop_retries()
    assert http_retry.send(client, "GET", URL).status_code == 503
    assert route.call_count == 1 and pauses == []


@respx.mock
def test_a_stop_during_the_wait_gives_up_with_the_last_response(client, monkeypatch):
    route = respx.get(URL).respond(503)
    monkeypatch.setattr(http_retry, "_pause", lambda seconds: http_retry.stop_retries())
    assert http_retry.send(client, "GET", URL).status_code == 503
    assert route.call_count == 1


@pytest.mark.regression
@respx.mock
def test_stopped_retries_raise_the_last_error(client, caplog):
    route = respx.get(URL).mock(side_effect=httpx.ConnectError("down"))
    http_retry.stop_retries()
    with caplog.at_level(logging.INFO, "bounty_board.adapters.http_retry"), pytest.raises(httpx.ConnectError):
        http_retry.send(client, "GET", f"{URL}?token=secret")
    assert route.call_count == 1
    assert "shutting down" in caplog.text and "secret" not in caplog.text


@respx.mock
def test_a_stop_during_the_wait_after_an_error_raises_it(client, monkeypatch):
    route = respx.get(URL).mock(side_effect=httpx.ReadTimeout("slow"))
    monkeypatch.setattr(http_retry, "_pause", lambda seconds: http_retry.stop_retries())
    with pytest.raises(httpx.ReadTimeout):
        http_retry.send(client, "GET", URL)
    assert route.call_count == 1


@respx.mock
def test_retries_work_again_after_resume(client):
    http_retry.stop_retries()
    http_retry.resume_retries()
    route = respx.get(URL).mock(side_effect=[httpx.Response(503), httpx.Response(200)])
    assert http_retry.send(client, "GET", URL).status_code == 200
    assert route.call_count == 2


# ------------------------------------------------------------------ downloads (stream)


@respx.mock
def test_a_stream_leaves_the_body_for_the_caller_to_read(client):
    respx.get(URL).respond(200, content=b"x" * 1000)
    response = http_retry.send(client, "GET", URL, stream=True)
    try:
        assert not response.is_closed and b"".join(response.iter_bytes(100)) == b"x" * 1000
    finally:
        response.close()


@respx.mock
def test_a_stream_is_tried_again_and_the_dropped_try_closed(client, pauses, monkeypatch):
    respx.get(URL).mock(side_effect=[httpx.Response(503), httpx.Response(200, stream=httpx.ByteStream(b"ok"))])
    closed = []
    real_close = httpx.Response.close
    monkeypatch.setattr(httpx.Response, "close", lambda self: (closed.append(self.status_code), real_close(self)))
    response = http_retry.send(client, "GET", URL, stream=True)
    assert response.status_code == 200 and 503 in closed and len(pauses) == 1
    assert response.read() == b"ok"  # the kept try is still open for the caller
    response.close()


@respx.mock
def test_a_stream_follows_redirects_when_asked(client):
    respx.get(URL).respond(302, headers={"Location": "https://files.test/zip"})
    respx.get("https://files.test/zip").respond(200, content=b"zip")
    response = http_retry.send(client, "GET", URL, stream=True, follow_redirects=True)
    assert response.read() == b"zip" and str(response.url) == "https://files.test/zip"
    response.close()
