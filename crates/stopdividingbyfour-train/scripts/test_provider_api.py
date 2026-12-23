import json
import unittest
from http.client import IncompleteRead
from io import BytesIO
from unittest.mock import MagicMock, call, patch
from urllib.error import HTTPError

from provider_api import post_json

URL = "https://example.invalid/count"


@patch("provider_api.time.sleep")
@patch("provider_api.urllib.request.urlopen")
class ProviderApiTest(unittest.TestCase):
    def test_timeout_then_rate_limit_then_success(self, urlopen, sleep):
        urlopen.side_effect = [
            TimeoutError(),
            HTTPError(URL, 429, "rate limit", {"Retry-After": "Wed, 21 Oct 2015 07:28:00 GMT"}, None),
            BytesIO(b'{"input_tokens": 3}'),
        ]
        body = {"text": "hello"}
        self.assertEqual(post_json(URL, body, {"X-Test": "yes"}), {"input_tokens": 3})
        self.assertEqual(sleep.call_args_list, [call(1), call(2)])
        request = urlopen.call_args.args[0]
        self.assertEqual(json.loads(request.data), body)
        self.assertEqual(request.get_header("Content-type"), "application/json")
        self.assertEqual(request.get_header("X-test"), "yes")

    def test_truncated_response_body_is_retried(self, urlopen, sleep):
        truncated = MagicMock()
        truncated.__enter__.return_value.read.side_effect = IncompleteRead(b'{"input_tokens":')
        urlopen.side_effect = [truncated, BytesIO(b'{"input_tokens": 3}')]
        self.assertEqual(post_json(URL, {}, {}), {"input_tokens": 3})
        sleep.assert_called_once_with(1)

    def test_server_error_honors_retry_after_and_stops_at_attempt_limit(self, urlopen, sleep):
        urlopen.side_effect = [HTTPError(URL, 529, "overloaded", {"Retry-After": "5"}, None), OSError()]
        with self.assertRaises(OSError):
            post_json(URL, {}, {}, attempts=2)
        sleep.assert_called_once_with(5)
        self.assertEqual(urlopen.call_count, 2)

    def test_client_error_is_not_retried(self, urlopen, sleep):
        urlopen.side_effect = HTTPError(URL, 400, "bad request", {}, None)
        with self.assertRaises(HTTPError):
            post_json(URL, {}, {})
        urlopen.assert_called_once()
        sleep.assert_not_called()
