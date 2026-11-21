# Direct CouchDB authorization reproducer

This is a **prepared, unexecuted runtime probe** for the non-admin `_security`
HTTP 500 recorded in `evidence/gateway-closure.json`. It does not change the
gateway, production configuration, CouchDB image or established data. Five pure
helper tests pass; they do not prove CouchDB behavior or cleanup against Docker.

The gateway fixture currently proves that Nginx blocks this route with 404 and
that the backend policy is unchanged. This separate probe exercises CouchDB
directly so a 500 cannot be concealed by that gateway block.

## Runtime boundary

Run only after a separate Docker validation slot is available. The script targets
the Linux/WSL local Unix socket explicitly and removes inherited Docker/Compose/
CouchDB/LokLM environment overrides. It does not read deployment `.env`, settings,
credentials, vaults or logs. It will not run from Windows directly.

The exact existing image is required:

```text
sha256:4018c37018bd1308562e6e85d3d3be2ecb7da764420daaa03d4043f5f664fdb9
```

That is the recorded packaged CouchDB 3.5.0 image from the gateway acceptance.
There is no mutable image override, pull, build or substitution. An unavailable
image is a failure before resource creation. This local image ID is provenance
from prior acceptance, not a fresh upstream authenticity claim.

Each invocation generates unique container/network/volume names and an ownership
label, synthetic administrator/member credentials, and a private temporary env
file. The container uses one CPU, 1 GiB RAM, 256 PIDs, an internal network and one
Docker-assigned ephemeral port on **127.0.0.1**. It has a new named data volume.
No LiveSync, knowledge service, model, GPU or TLS gateway starts.

Only exact name-and-label matched resources are removed in `finally`; the
container is removed by its inspected ID. There is no prune, project-wide down,
existing-container restart or filesystem tree deletion. Cleanup failure is a
failed run, with affected resource kinds retained in the report. An inspection
failure is marked unknown rather than claimed clean. If the process is forcibly
killed outside Python, review the report's unique fixture name before any manual
cleanup; never broaden cleanup to unrelated resources.

The command checks a 240-second execution deadline between operations; startup
is separately limited to 60 seconds, each HTTP request to at most 5 seconds and
each Docker command to at most 30 seconds. Cleanup has a separate bounded allowance
(at most seven commands of 20 seconds). These are operational timeout bounds,
not measurements of actual runtime.

## Manual testing

1. With no Docker access needed, run from the checkout root:

   ```sh
   python3 deploy/knowledge/test_couchdb_authorization.py --self-test
   ```

   Expect five passing helper tests: 500 rejection, policy invariance, exact
   loopback/image/label validation, scoped cleanup identity and secret redaction/
   inherited environment filtering. This mode starts no services or subprocesses.

2. After the runtime slot is granted, use Linux/WSL with the existing exact image
   already cached and select a **new** report path:

   ```sh
   python3 deploy/knowledge/test_couchdb_authorization.py --run \
     --output deploy/knowledge/reports/couchdb-authorization-001.json
   ```

   `--run` is required; importing the module or ordinary unit discovery cannot
   launch Docker. The report directory is ignored by Git. Existing report files
   are refused rather than overwritten.

3. The fixture creates a synthetic user and database with exactly the initializer's
   policy shape: administrator `fixture-admin`, member `loklm-sync`, no roles.
   Confirm the member can read the database. Anonymous, wrong-password and valid
   non-admin attempts each PUT a valid empty admins/members security object.
   Each must return **401 or 403**, and an administrator GET after each attempt
   must return the exact original policy. Any changed policy stops later probes.

4. A 500 with unchanged policy remains a failed authorization result. The probe
   still performs the administrator positive control when policy is intact:
   PUT the original valid policy and verify successful response plus unchanged
   readback. This distinguishes a working authorized endpoint from blanket failure.

5. Review status, bounded `error`/`reason`, request IDs, baseline/final policy
   hashes and only this disposable container's request-window logs. Generated
   credentials/Basic encodings and Authorization lines are redacted; raw response
   bodies, environment and full Docker outputs are not retained. Logs are limited
   to 120 lines and 16,000 retained characters. Do not treat a 500 as a permission
   pass or infer its cause without the exception evidence.

6. Expect exit 0 only when all behavior checks and cleanup succeed. Any 500,
   policy mutation, setup issue or unverified cleanup yields nonzero. The final
   report records the source SHA256 and exact image. Once inspected, a subsequent
   correction needs a fresh report and rerun; never overwrite the historical 500.

Actual Unraid/device networking and Obsidian UI access are unnecessary for this
backend diagnosis. They remain separate acceptance gates after the local defect
is understood. No runtime result is claimed by this preparation document.
