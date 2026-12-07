"""Extract the smoke process streams and GPU evidence from a local Nsight export."""
import json
from pathlib import Path
import re
import sqlite3
import sys


def main(directory):
    with sqlite3.connect(directory / "cuda.sqlite") as db:
        db.row_factory = sqlite3.Row
        streams = dict(db.execute("""
            select files.value, contents.value
            from ProcessStreams as streams
            join StringIds as files on streams.filenameId = files.id
            join StringIds as contents on streams.contentId = contents.id
            where files.value like '%/streams/%'
        """).fetchall())
        logs = {}
        for channel in ("stdout", "stderr"):
            bodies = [body for filename, body in streams.items()
                      if Path(filename).name.startswith(channel + "_")]
            if len(bodies) > 1 or (channel == "stdout" and not bodies):
                raise ValueError(f"Expected one CUDA smoke {channel} stream")
            logs[channel] = bodies[0] if bodies else ""
            (directory / f"model-{channel}.log").write_text(logs[channel], encoding="utf-8")
        stdout = logs["stdout"]
        if "cuda_smoke=finished" not in stdout:
            return

        pid = int(re.search(r"^pid=(\d+) ", stdout, re.MULTILINE)[1])
        global_pid = db.execute("""
            select distinct globalPid from CUPTI_ACTIVITY_KIND_KERNEL
            where (globalPid >> 24) & 16777215 = ?
        """, (pid,)).fetchone()[0]
        epoch = db.execute("select utcEpochNs from TARGET_INFO_SESSION_START_TIME").fetchone()[0]
        start, end = [int(re.search(rf"^generation_{phase}_unix_ns=(\d+)$", stdout, re.MULTILINE)[1]) - epoch
                      for phase in ("start", "end")]
        devices = [dict(row) for row in db.execute("""
            select g.id, g.name, g.busLocation, g.computeMajor, g.computeMinor,
                   count(*) as kernel_launches
            from CUPTI_ACTIVITY_KIND_KERNEL as k
            join TARGET_INFO_GPU as g on k.deviceId = g.id
            where k.globalPid = ? group by g.id
        """, (global_pid,))]
        kernels = [dict(row) for row in db.execute("""
            select names.value as kernel, count(*) as launches,
                   sum(k.end - k.start) as duration_ns
            from CUPTI_ACTIVITY_KIND_KERNEL as k
            join StringIds as names on k.shortName = names.id
            where k.globalPid = ? and k.start >= ? and k.end <= ?
            group by k.shortName order by duration_ns desc
        """, (global_pid, start, end))]
        if len(devices) != 1 or devices[0]["name"] != "NVIDIA GeForce RTX 5090" or not kernels:
            raise ValueError("No matching RTX 5090 generation kernel trace")
        peak = db.execute("""
            select max(live_bytes) from (
                select sum(case memoryOperationType when 0 then bytes else -bytes end)
                    over (order by start rows unbounded preceding) as live_bytes
                from CUDA_GPU_MEMORY_USAGE_EVENTS
                where globalPid = ? and deviceId = ? and memKind = 2
                    and memoryOperationType in (0, 1)
            )
        """, (global_pid, devices[0]["id"])).fetchone()[0]
        if peak is None or peak <= 0:
            raise ValueError("CUDA device allocation trace is missing")
        result = {
            "pid": pid,
            "global_pid": global_pid,
            "devices": devices,
            "generation_start_ns_from_trace_epoch": start,
            "generation_end_ns_from_trace_epoch": end,
            "generation_kernel_launches": sum(row["launches"] for row in kernels),
            "generation_kernels": kernels,
            "peak_traced_device_allocation_bytes": peak,
        }
        (directory / "kernel-evidence.json").write_text(
            json.dumps(result, indent=2) + "\n", encoding="utf-8"
        )


if __name__ == "__main__":
    main(Path(sys.argv[1]))
