"""JSON requests for provider token counts."""

import json
import math
import time
import urllib.error
import urllib.request
from http.client import IncompleteRead


def retry_delay(headers, backoff):
    try:
        seconds = float(headers.get("Retry-After", "0"))
    except ValueError:
        # HTTP dates and malformed values fall back to exponential backoff.
        return backoff
    return max(backoff, seconds) if math.isfinite(seconds) else backoff


def post_json(url, body, headers, attempts=8):
    if attempts < 1:
        raise ValueError("attempts must be positive")
    request = urllib.request.Request(
        url, json.dumps(body).encode(), {"Content-Type": "application/json", **headers}
    )
    for attempt in range(attempts):
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                return json.load(response)
        except (OSError, IncompleteRead) as error:
            if attempt == attempts - 1:
                raise
            delay = 2**attempt
            if isinstance(error, urllib.error.HTTPError):
                if error.code != 429 and not 500 <= error.code < 600:
                    raise
                with error:
                    delay = retry_delay(error.headers or {}, delay)
            time.sleep(delay)
