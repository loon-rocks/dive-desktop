#!/usr/bin/env python3
import os
import sys


def fail(message: str) -> int:
    print(f"ci-check-gate: FAILED - {message}", file=sys.stderr)
    return 1


def main() -> int:
    event_name = os.environ.get("GITHUB_EVENT_NAME", "").strip()
    routing_result = os.environ.get("ROUTING_RESULT", "").strip()
    routing_route = os.environ.get("ROUTING_ROUTE", "").strip()
    routing_run_native = os.environ.get("ROUTING_RUN_NATIVE", "").strip()
    portable_result = os.environ.get("PORTABLE_RESULT", "").strip()
    native_result = os.environ.get("NATIVE_RESULT", "").strip()

    if not event_name:
        return fail("missing GITHUB_EVENT_NAME")
    if routing_result != "success":
        return fail(f"routing job did not succeed (result={routing_result or 'missing'})")
    if portable_result != "success":
        return fail(f"portable job did not succeed (result={portable_result or 'missing'})")

    decision = (routing_route, routing_run_native)
    if decision == ("native", "true"):
        if native_result != "success":
            return fail(
                f"native job was required but did not succeed (result={native_result or 'missing'})"
            )
        print(
            f"ci-check-gate: PASSED (event={event_name}, route=native, portable=success, native=success)"
        )
        return 0

    if decision == ("portable-only", "false"):
        if event_name != "pull_request":
            return fail(f"portable-only routing is forbidden on event={event_name}")
        if native_result != "skipped":
            return fail(
                f"portable-only PR requires skipped native job (result={native_result or 'missing'})"
            )
        print(
            "ci-check-gate: PASSED (event=pull_request, route=portable-only, portable=success, native=skipped)"
        )
        return 0

    return fail(
        f"invalid or missing routing outputs (route={routing_route or 'missing'}, run_native={routing_run_native or 'missing'})"
    )


if __name__ == "__main__":
    sys.exit(main())
