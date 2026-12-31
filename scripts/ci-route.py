#!/usr/bin/env python3
import argparse
import os
import re
import subprocess
import sys
from pathlib import Path

SHA_RE = re.compile(r"^[0-9a-f]{40}$")
RENAME_OR_COPY_RE = re.compile(r"^[RC][0-9]+$")
ALLOWED_MODES = frozenset({"000000", "100644", "100755"})
PORTABLE_PATTERNS = (
    re.compile(r"^[^/\x00-\x1f\x7f\\]+\.md$"),
    re.compile(r"^(?:docs|tasks)/(?:[^/\x00-\x1f\x7f\\]+/)*[^/\x00-\x1f\x7f\\]+\.md$"),
    re.compile(r"^crates/ui/src/(?:[^/\x00-\x1f\x7f\\]+/)*[^/\x00-\x1f\x7f\\]+\.rs$"),
    re.compile(r"^crates/ui/styles/(?:[^/\x00-\x1f\x7f\\]+/)*[^/\x00-\x1f\x7f\\]+\.css$"),
)


class IncompleteDiffError(Exception):
    pass


def sanitize_reason(text: str) -> str:
    cleaned = re.sub(r"[^A-Za-z0-9._:/-]+", "_", text).strip("_")
    return cleaned[:120] or "unspecified"


def is_portable_path(path: str) -> bool:
    if not path or path.startswith("/") or "\\" in path:
        return False
    if any(seg in ("", ".", "..") for seg in path.split("/")):
        return False
    return any(pattern.fullmatch(path) for pattern in PORTABLE_PATTERNS)


def parse_raw_diff_z(raw: bytes) -> list[str]:
    if not raw:
        raise IncompleteDiffError("empty-diff")
    if not raw.endswith(b"\x00"):
        raise IncompleteDiffError("unterminated-diff")

    tokens = raw[:-1].split(b"\x00")
    paths: list[str] = []
    idx = 0
    while idx < len(tokens):
        try:
            header = tokens[idx].decode("utf-8", errors="strict")
        except UnicodeDecodeError as exc:
            raise IncompleteDiffError("non-utf8-header") from exc
        idx += 1

        if not header.startswith(":"):
            raise IncompleteDiffError("malformed-diff-header")
        parts = header[1:].split(" ")
        if len(parts) != 5:
            raise IncompleteDiffError("malformed-diff-header")
        old_mode, new_mode, _old_oid, _new_oid, status = parts

        if old_mode not in ALLOWED_MODES or new_mode not in ALLOWED_MODES:
            raise IncompleteDiffError(f"unsupported-mode:{old_mode}-{new_mode}")

        if status in ("A", "M", "D"):
            expected_paths = 1
        elif RENAME_OR_COPY_RE.fullmatch(status):
            expected_paths = 2
        else:
            raise IncompleteDiffError(f"unsupported-status:{status}")

        if idx + expected_paths > len(tokens):
            raise IncompleteDiffError("truncated-diff-record")

        for _ in range(expected_paths):
            try:
                path = tokens[idx].decode("utf-8", errors="strict")
            except UnicodeDecodeError as exc:
                raise IncompleteDiffError("non-utf8-path") from exc
            idx += 1
            paths.append(path)

    return paths


def run_git(repo: Path, *args: str) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run(
        ["git", *args],
        cwd=str(repo),
        capture_output=True,
        check=False,
    )


def classify_pr(repo: Path, base_sha: str, head_sha: str) -> tuple[str, str, str, list[str]]:
    if not SHA_RE.fullmatch(base_sha) or not SHA_RE.fullmatch(head_sha):
        return "native", "true", "incomplete-diff:invalid-sha", []

    shallow = run_git(repo, "rev-parse", "--is-shallow-repository")
    if shallow.returncode != 0 or shallow.stdout.strip() != b"false":
        return "native", "true", "incomplete-diff:shallow-repo", []

    for sha in (base_sha, head_sha):
        if run_git(repo, "cat-file", "-e", f"{sha}^{{commit}}").returncode != 0:
            return "native", "true", "incomplete-diff:missing-commit", []

    mb = run_git(repo, "merge-base", "--all", base_sha, head_sha)
    merge_base = mb.stdout.decode("utf-8", errors="replace").strip()
    if mb.returncode != 0 or not SHA_RE.fullmatch(merge_base):
        return "native", "true", "incomplete-diff:no-merge-base", []

    diff = run_git(repo, "diff", "--raw", "-z", "-M", "--no-ext-diff", merge_base, head_sha)
    if diff.returncode != 0:
        return "native", "true", "incomplete-diff:diff-failed", []

    try:
        paths = parse_raw_diff_z(diff.stdout)
    except IncompleteDiffError as exc:
        return "native", "true", f"incomplete-diff:{exc}", []

    native_paths = [p for p in paths if not is_portable_path(p)]
    if native_paths:
        return "native", "true", f"native-paths:{len(native_paths)}-of-{len(paths)}", native_paths
    return "portable-only", "false", f"portable-only:{len(paths)}-paths", []


def write_outputs(route: str, run_native: str, reason: str) -> None:
    safe_reason = sanitize_reason(reason)
    output_file = os.environ.get("GITHUB_OUTPUT", "")
    if output_file:
        with open(output_file, "a", encoding="utf-8") as f:
            f.write(f"route={route}\n")
            f.write(f"run_native={run_native}\n")
            f.write(f"reason={safe_reason}\n")
    print(f"route={route} run_native={run_native} reason={safe_reason}")


def main() -> int:
    parser = argparse.ArgumentParser(description="Classify Dive Desktop CI routing.")
    parser.add_argument("--repo", default=".", help="Path to git repository")
    args = parser.parse_args()

    event_name = os.environ.get("GITHUB_EVENT_NAME", "").strip()
    if event_name != "pull_request":
        write_outputs("native", "true", f"event:{event_name or 'unknown'}")
        return 0

    base_sha = os.environ.get("PR_BASE_SHA", "").strip()
    head_sha = os.environ.get("PR_HEAD_SHA", "").strip()
    route, run_native, reason, native_paths = classify_pr(Path(args.repo), base_sha, head_sha)
    for path in native_paths[:20]:
        print(f"native-trigger: {path!r}")
    write_outputs(route, run_native, reason)
    return 0


if __name__ == "__main__":
    sys.exit(main())
