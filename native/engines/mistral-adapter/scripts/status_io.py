"""Atomic status publication with bounded Windows reader-lock recovery."""
import json
from pathlib import Path
import time


def write_status(path, value):
    """Keep the old valid status until replacement succeeds; fail on a lasting lock.

    Windows readers can briefly deny delete sharing, including a status monitor.
    Retry only those replacement errors, for at most five seconds. Serialization,
    disk errors and other failures are not swallowed; no compiler is relaunched.
    The supervisor owns this path exclusively.
    """
    path = Path(path)
    temporary = path.with_suffix('.tmp')
    encoded = json.dumps(value, indent=2, allow_nan=False) + '\n'
    temporary.write_text(encoded, encoding='utf-8')
    for attempt in range(101):
        try:
            temporary.replace(path)
            return
        except PermissionError as error:
            if getattr(error, 'winerror', None) not in (5, 32, 33) or attempt == 100:
                raise
            time.sleep(.05)
