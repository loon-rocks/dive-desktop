#!/usr/bin/env python3
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ROUTE_SCRIPT = ROOT / "scripts" / "ci-route.py"
GATE_SCRIPT = ROOT / "scripts" / "ci-check-gate.py"
WORKFLOW_PATH = ROOT / ".github" / "workflows" / "ci.yaml"


def load_yaml(path: Path) -> dict:
    try:
        import yaml  # type: ignore

        with path.open("r", encoding="utf-8") as f:
            return yaml.safe_load(f)
    except ImportError:
        out = subprocess.check_output(
            [
                "ruby",
                "-ryaml",
                "-rjson",
                "-e",
                "puts JSON.generate(YAML.load_file(ARGV[0]))",
                str(path),
            ],
            text=True,
        )
        return json.loads(out)


def git(cwd: Path, *args: str) -> str:
    env = os.environ.copy()
    env.update(
        {
            "GIT_CONFIG_GLOBAL": "/dev/null",
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_AUTHOR_NAME": "Test",
            "GIT_AUTHOR_EMAIL": "test@example.com",
            "GIT_COMMITTER_NAME": "Test",
            "GIT_COMMITTER_EMAIL": "test@example.com",
        }
    )
    proc = subprocess.run(
        ["git", *args],
        cwd=str(cwd),
        env=env,
        capture_output=True,
        text=True,
        check=True,
    )
    return proc.stdout.strip()


def init_fixture_repo(root: Path) -> str:
    git(root, "init", "-b", "main")
    seed_files = {
        "README.md": "# Dive\n",
        "Cargo.toml": "[workspace]\n",
        "Cargo.lock": "# lock\n",
        "mise.toml": "[tools]\n",
        "crates/ui/src/app.rs": "pub fn app() {}\n",
        "crates/ui/src/old.rs": "pub fn old() {}\n",
        "crates/ui/styles/tokens.css": ":root {}\n",
        "crates/ipc/src/lib.rs": "pub struct Msg;\n",
        "crates/app/src/main.rs": "fn main() {}\n",
        "crates/app/src/old.rs": "pub fn old() {}\n",
        "scripts/old.sh": "#!/bin/sh\n",
    }
    for rel, content in seed_files.items():
        p = root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(content, encoding="utf-8")
    git(root, "add", ".")
    git(root, "commit", "-m", "initial")
    return git(root, "rev-parse", "HEAD")


def run_route(
    repo: Path,
    *,
    event_name: str = "pull_request",
    base_sha: str = "",
    head_sha: str = "",
) -> tuple[subprocess.CompletedProcess[str], dict[str, str]]:
    with tempfile.NamedTemporaryFile("w+", encoding="utf-8", delete=False) as tf:
        output_path = Path(tf.name)
    try:
        env = os.environ.copy()
        env.update(
            {
                "GITHUB_EVENT_NAME": event_name,
                "PR_BASE_SHA": base_sha,
                "PR_HEAD_SHA": head_sha,
                "GITHUB_OUTPUT": str(output_path),
                "GIT_CONFIG_GLOBAL": "/dev/null",
                "GIT_CONFIG_NOSYSTEM": "1",
            }
        )
        proc = subprocess.run(
            [sys.executable, str(ROUTE_SCRIPT), "--repo", str(repo)],
            env=env,
            capture_output=True,
            text=True,
        )
        outputs: dict[str, str] = {}
        for line in output_path.read_text(encoding="utf-8").splitlines():
            if "=" in line:
                k, v = line.split("=", 1)
                outputs[k] = v
        return proc, outputs
    finally:
        output_path.unlink(missing_ok=True)


def run_gate(
    *,
    event_name: str,
    routing_result: str,
    routing_route: str,
    routing_run_native: str,
    portable_result: str,
    native_result: str,
) -> subprocess.CompletedProcess[str]:
    env = os.environ.copy()
    env.update(
        {
            "GITHUB_EVENT_NAME": event_name,
            "ROUTING_RESULT": routing_result,
            "ROUTING_ROUTE": routing_route,
            "ROUTING_RUN_NATIVE": routing_run_native,
            "PORTABLE_RESULT": portable_result,
            "NATIVE_RESULT": native_result,
        }
    )
    return subprocess.run(
        [sys.executable, str(GATE_SCRIPT)],
        env=env,
        capture_output=True,
        text=True,
    )


def eval_gha_expr(expr: str, ctx: dict[str, str]) -> bool:
    """Evaluate the subset of GitHub Actions expressions used in job `if:` guards."""
    text = expr.strip()
    if text.startswith("${{") and text.endswith("}}"):
        text = text[3:-2].strip()

    token_re = re.compile(
        r"\s*(?:(&&|\|\||==|!=|\(|\))|'([^']*)'|([A-Za-z_][A-Za-z0-9_.-]*(?:\(\))?))"
    )
    tokens: list[tuple[str, str]] = []
    pos = 0
    while pos < len(text):
        m = token_re.match(text, pos)
        if not m:
            raise ValueError(f"Unsupported GHA expression token at {pos}: {text[pos:]!r}")
        pos = m.end()
        if m.group(1) is not None:
            tokens.append(("OP", m.group(1)))
        elif m.group(2) is not None:
            tokens.append(("STR", m.group(2)))
        elif m.group(3) is not None:
            tokens.append(("IDENT", m.group(3)))

    idx = 0

    def peek() -> tuple[str, str] | None:
        return tokens[idx] if idx < len(tokens) else None

    def consume() -> tuple[str, str]:
        nonlocal idx
        tok = tokens[idx]
        idx += 1
        return tok

    def parse_or() -> object:
        val = parse_and()
        while peek() == ("OP", "||"):
            consume()
            rhs = parse_and()
            val = bool(val) or bool(rhs)
        return val

    def parse_and() -> object:
        val = parse_cmp()
        while peek() == ("OP", "&&"):
            consume()
            rhs = parse_cmp()
            val = bool(val) and bool(rhs)
        return val

    def parse_cmp() -> object:
        val = parse_primary()
        if peek() in (("OP", "=="), ("OP", "!=")):
            op = consume()[1]
            rhs = parse_primary()
            return (val == rhs) if op == "==" else (val != rhs)
        return val

    def parse_primary() -> object:
        tok = consume()
        if tok == ("OP", "("):
            val = parse_or()
            if consume() != ("OP", ")"):
                raise ValueError("Missing closing parenthesis")
            return val
        if tok[0] == "STR":
            return tok[1]
        if tok[0] == "IDENT":
            ident = tok[1]
            if ident == "always()":
                return True
            if ident == "success()":
                return ctx.get("success()", "false") == "true"
            return ctx.get(ident, "")
        raise ValueError(f"Unexpected token: {tok}")

    result = parse_or()
    if idx != len(tokens):
        raise ValueError(f"Trailing tokens in expression: {tokens[idx:]}")
    return bool(result)


class RoutingTests(unittest.TestCase):
    def make_pr_change(self, mutate_fn) -> tuple[subprocess.CompletedProcess[str], dict[str, str]]:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp) / "repo"
            repo.mkdir()
            base = init_fixture_repo(repo)
            git(repo, "checkout", "-b", "pr-branch")
            mutate_fn(repo)
            git(repo, "add", "-A")
            git(repo, "commit", "--allow-empty", "-m", "pr change")
            head = git(repo, "rev-parse", "HEAD")
            return run_route(repo, event_name="pull_request", base_sha=base, head_sha=head)

    def test_non_pr_events_always_require_native(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp) / "repo"
            repo.mkdir()
            sha = init_fixture_repo(repo)
            for event in ("push", "workflow_dispatch", "schedule", ""):
                with self.subTest(event=event):
                    proc, out = run_route(repo, event_name=event, base_sha=sha, head_sha=sha)
                    self.assertEqual(proc.returncode, 0, proc.stderr)
                    self.assertEqual(out.get("route"), "native")
                    self.assertEqual(out.get("run_native"), "true")

    def test_docs_only_pr_is_portable(self) -> None:
        def mutate(repo: Path) -> None:
            (repo / "README.md").write_text("# Updated\n", encoding="utf-8")
            (repo / "docs").mkdir(exist_ok=True)
            (repo / "docs" / "ci.md").write_text("docs\n", encoding="utf-8")
            (repo / "tasks" / "plan").mkdir(parents=True, exist_ok=True)
            (repo / "tasks" / "plan" / "todo.md").write_text("- [x] item\n", encoding="utf-8")

        proc, out = self.make_pr_change(mutate)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(out.get("route"), "portable-only")
        self.assertEqual(out.get("run_native"), "false")

    def test_ui_only_pr_is_portable(self) -> None:
        def mutate(repo: Path) -> None:
            (repo / "crates/ui/src/app.rs").write_text("pub fn app() { let _ = 1; }\n", encoding="utf-8")
            (repo / "crates/ui/styles/tokens.css").write_text(":root { --x: #111; }\n", encoding="utf-8")

        proc, out = self.make_pr_change(mutate)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(out.get("route"), "portable-only")
        self.assertEqual(out.get("run_native"), "false")

    def test_mixed_docs_and_ui_pr_is_portable(self) -> None:
        def mutate(repo: Path) -> None:
            (repo / "README.md").write_text("# Updated\n", encoding="utf-8")
            (repo / "crates/ui/src/app.rs").write_text("pub fn app() { let _ = 2; }\n", encoding="utf-8")

        proc, out = self.make_pr_change(mutate)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(out.get("route"), "portable-only")
        self.assertEqual(out.get("run_native"), "false")

    def test_merge_base_ignores_unrelated_main_native_commits(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp) / "repo"
            repo.mkdir()
            init_fixture_repo(repo)
            git(repo, "checkout", "-b", "pr-branch")
            (repo / "README.md").write_text("# PR docs edit\n", encoding="utf-8")
            git(repo, "add", "README.md")
            git(repo, "commit", "-m", "docs edit")
            pr_head = git(repo, "rev-parse", "HEAD")

            git(repo, "checkout", "main")
            (repo / "crates/app/src/main.rs").write_text("fn main() { println!(\"new\"); }\n", encoding="utf-8")
            git(repo, "add", "crates/app/src/main.rs")
            git(repo, "commit", "-m", "main native edit")
            main_head = git(repo, "rev-parse", "HEAD")

            proc, out = run_route(repo, event_name="pull_request", base_sha=main_head, head_sha=pr_head)
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertEqual(out.get("route"), "portable-only")
            self.assertEqual(out.get("run_native"), "false")

    def test_deletions_handled_for_portable_and_native(self) -> None:
        proc, out = self.make_pr_change(lambda repo: (repo / "crates/ui/src/old.rs").unlink())
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(out.get("route"), "portable-only")
        self.assertEqual(out.get("run_native"), "false")

        for native_del in ("crates/app/src/old.rs", "scripts/old.sh"):
            with self.subTest(path=native_del):
                proc, out = self.make_pr_change(lambda repo, p=native_del: (repo / p).unlink())
                self.assertEqual(proc.returncode, 0, proc.stderr)
                self.assertEqual(out.get("route"), "native")
                self.assertEqual(out.get("run_native"), "true")

    def test_renames_check_both_sides(self) -> None:
        proc, out = self.make_pr_change(
            lambda repo: (repo / "crates/ui/src/old.rs").rename(repo / "crates/ui/src/renamed.rs")
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(out.get("route"), "portable-only")
        self.assertEqual(out.get("run_native"), "false")

        proc, out = self.make_pr_change(
            lambda repo: (repo / "crates/app/src/old.rs").rename(repo / "crates/ui/src/moved.rs")
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(out.get("route"), "native")
        self.assertEqual(out.get("run_native"), "true")

        proc, out = self.make_pr_change(
            lambda repo: (repo / "crates/ui/src/old.rs").rename(repo / "crates/ipc/src/moved.rs")
        )
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(out.get("route"), "native")
        self.assertEqual(out.get("run_native"), "true")

    def test_native_and_unknown_paths_require_macos(self) -> None:
        native_paths = [
            "crates/ipc/src/lib.rs",
            "crates/app/src/main.rs",
            "Cargo.toml",
            "Cargo.lock",
            "crates/ui/Cargo.toml",
            "crates/ipc/Cargo.toml",
            "crates/app/Cargo.toml",
            "crates/ui/Trunk.toml",
            "crates/ui/index.html",
            "crates/ui/assets/fonts/OFL.txt",
            "rust-toolchain.toml",
            ".tool-versions",
            ".github/workflows/ci.yaml",
            ".github/README.md",
            "mise.toml",
            "mise.ci.toml",
            "scripts/ci-release.sh",
            "scripts/check-colours.sh",
            "cliff.toml",
            "shots/all.toml",
            "crates/ui/src/data.json",
            "crates/app/README.md",
            "unknown.txt",
            ".gitignore",
        ]
        for rel in native_paths:
            with self.subTest(path=rel):
                def mutate(repo: Path, target: str = rel) -> None:
                    p = repo / target
                    p.parent.mkdir(parents=True, exist_ok=True)
                    p.write_text("changed\n", encoding="utf-8")

                proc, out = self.make_pr_change(mutate)
                self.assertEqual(proc.returncode, 0, proc.stderr)
                self.assertEqual(out.get("route"), "native")
                self.assertEqual(out.get("run_native"), "true")

    def test_mixed_portable_and_native_requires_macos(self) -> None:
        def mutate(repo: Path) -> None:
            (repo / "README.md").write_text("# Updated\n", encoding="utf-8")
            (repo / "crates/ui/src/app.rs").write_text("pub fn app() { let _ = 3; }\n", encoding="utf-8")
            (repo / "crates/ipc/src/lib.rs").write_text("pub struct Msg(pub u8);\n", encoding="utf-8")

        proc, out = self.make_pr_change(mutate)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(out.get("route"), "native")
        self.assertEqual(out.get("run_native"), "true")

    def test_special_filenames_are_handled_safely(self) -> None:
        def mutate_portable(repo: Path) -> None:
            (repo / "docs").mkdir(exist_ok=True)
            (repo / 'docs/my "quoted" $(not-executed) `tick`.md').write_text("ok\n", encoding="utf-8")
            (repo / "-leading-dash.md").write_text("ok\n", encoding="utf-8")

        proc, out = self.make_pr_change(mutate_portable)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(out.get("route"), "portable-only")
        self.assertEqual(out.get("run_native"), "false")

        def mutate_newline_doc(repo: Path) -> None:
            (repo / "docs").mkdir(exist_ok=True)
            (repo / "docs/line1\nline2.md").write_text("nope\n", encoding="utf-8")

        proc, out = self.make_pr_change(mutate_newline_doc)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(out.get("route"), "native")
        self.assertEqual(out.get("run_native"), "true")

        def mutate_native_shell_chars(repo: Path) -> None:
            (repo / 'scripts/bad $(touch pwned).sh').write_text("#!/bin/sh\n", encoding="utf-8")

        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp) / "repo"
            repo.mkdir()
            base = init_fixture_repo(repo)
            git(repo, "checkout", "-b", "pr-branch")
            mutate_native_shell_chars(repo)
            git(repo, "add", "-A")
            git(repo, "commit", "-m", "shell chars")
            head = git(repo, "rev-parse", "HEAD")
            proc, out = run_route(repo, event_name="pull_request", base_sha=base, head_sha=head)
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertEqual(out.get("route"), "native")
            self.assertEqual(out.get("run_native"), "true")
            self.assertFalse((repo / "pwned").exists())

    def test_symlink_typechange_and_added_symlink_require_native(self) -> None:
        def mutate_typechange(repo: Path) -> None:
            (repo / "README.md").unlink()
            (repo / "README.md").symlink_to("Cargo.toml")

        proc, out = self.make_pr_change(mutate_typechange)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(out.get("route"), "native")
        self.assertEqual(out.get("run_native"), "true")

        def mutate_added_symlink(repo: Path) -> None:
            (repo / "docs").mkdir(exist_ok=True)
            (repo / "docs" / "link.md").symlink_to("../Cargo.toml")

        proc, out = self.make_pr_change(mutate_added_symlink)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(out.get("route"), "native")
        self.assertEqual(out.get("run_native"), "true")

    def test_incomplete_or_empty_diffs_fail_closed_to_native(self) -> None:
        proc, out = self.make_pr_change(lambda _repo: None)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        self.assertEqual(out.get("route"), "native")
        self.assertEqual(out.get("run_native"), "true")

        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp) / "repo"
            repo.mkdir()
            sha = init_fixture_repo(repo)

            for base, head in (
                ("", sha),
                (sha, ""),
                ("not-a-sha", sha),
                ("0" * 40, sha),
            ):
                with self.subTest(base=base, head=head):
                    proc, out = run_route(repo, event_name="pull_request", base_sha=base, head_sha=head)
                    self.assertEqual(proc.returncode, 0, proc.stderr)
                    self.assertEqual(out.get("route"), "native")
                    self.assertEqual(out.get("run_native"), "true")

            shallow = Path(tmp) / "shallow"
            git(Path(tmp), "clone", "--depth=1", f"file://{repo}", str(shallow))
            shallow_sha = git(shallow, "rev-parse", "HEAD")
            proc, out = run_route(shallow, event_name="pull_request", base_sha=shallow_sha, head_sha=shallow_sha)
            self.assertEqual(proc.returncode, 0, proc.stderr)
            self.assertEqual(out.get("route"), "native")
            self.assertEqual(out.get("run_native"), "true")


class GateTests(unittest.TestCase):
    def test_valid_pass_cases(self) -> None:
        valid_cases = [
            ("pull_request", "success", "portable-only", "false", "success", "skipped"),
            ("pull_request", "success", "native", "true", "success", "success"),
            ("push", "success", "native", "true", "success", "success"),
            ("workflow_dispatch", "success", "native", "true", "success", "success"),
        ]
        for case in valid_cases:
            with self.subTest(case=case):
                proc = run_gate(
                    event_name=case[0],
                    routing_result=case[1],
                    routing_route=case[2],
                    routing_run_native=case[3],
                    portable_result=case[4],
                    native_result=case[5],
                )
                self.assertEqual(proc.returncode, 0, proc.stderr)

    def test_fail_closed_cases(self) -> None:
        failing_cases = [
            ("routing failure", "pull_request", "failure", "portable-only", "false", "success", "skipped"),
            ("routing cancelled", "pull_request", "cancelled", "portable-only", "false", "success", "skipped"),
            ("routing skipped", "pull_request", "skipped", "portable-only", "false", "success", "skipped"),
            ("routing missing", "pull_request", "", "portable-only", "false", "success", "skipped"),
            ("portable failure", "pull_request", "success", "portable-only", "false", "failure", "skipped"),
            ("portable cancelled", "pull_request", "success", "portable-only", "false", "cancelled", "skipped"),
            ("portable skipped", "pull_request", "success", "portable-only", "false", "skipped", "skipped"),
            ("portable missing", "pull_request", "success", "portable-only", "false", "", "skipped"),
            ("native failure", "pull_request", "success", "native", "true", "success", "failure"),
            ("native cancelled", "pull_request", "success", "native", "true", "success", "cancelled"),
            ("native unexpected skip on PR", "pull_request", "success", "native", "true", "success", "skipped"),
            ("native unexpected skip on main", "push", "success", "native", "true", "success", "skipped"),
            ("native missing", "push", "success", "native", "true", "success", ""),
            ("portable-only forbidden on push", "push", "success", "portable-only", "false", "success", "skipped"),
            ("portable-only forbidden on dispatch", "workflow_dispatch", "success", "portable-only", "false", "success", "skipped"),
            ("missing route", "pull_request", "success", "", "false", "success", "skipped"),
            ("missing run_native", "pull_request", "success", "portable-only", "", "success", "skipped"),
            ("unknown route", "pull_request", "success", "docs", "false", "success", "skipped"),
            ("unknown run_native", "pull_request", "success", "portable-only", "no", "success", "skipped"),
            ("contradictory portable-only + true", "pull_request", "success", "portable-only", "true", "success", "success"),
            ("contradictory native + false", "pull_request", "success", "native", "false", "success", "skipped"),
            ("portable-only with native failure", "pull_request", "success", "portable-only", "false", "success", "failure"),
            ("portable-only with native cancelled", "pull_request", "success", "portable-only", "false", "success", "cancelled"),
            ("portable-only with unexpected native success", "pull_request", "success", "portable-only", "false", "success", "success"),
            ("missing event_name", "", "success", "native", "true", "success", "success"),
        ]
        for label, *args in failing_cases:
            with self.subTest(label=label):
                proc = run_gate(
                    event_name=args[0],
                    routing_result=args[1],
                    routing_route=args[2],
                    routing_run_native=args[3],
                    portable_result=args[4],
                    native_result=args[5],
                )
                self.assertTrue(GATE_SCRIPT.exists(), "ci-check-gate.py must exist")
                self.assertEqual(proc.returncode, 1, f"expected gate exit 1 for {label}, stderr={proc.stderr!r}")
                self.assertIn("ci-check-gate: FAILED", proc.stderr)


class WorkflowContractTests(unittest.TestCase):
    def test_single_workflow_without_path_filters_or_pr_secrets(self) -> None:
        workflows = sorted((ROOT / ".github" / "workflows").glob("*.y*ml"))
        self.assertEqual([w.name for w in workflows], ["ci.yaml"])

        doc = load_yaml(WORKFLOW_PATH)
        triggers = doc.get("on") if "on" in doc else doc.get(True)
        self.assertIsInstance(triggers, dict)
        self.assertEqual(set(triggers.keys()), {"push", "pull_request", "workflow_dispatch"})
        self.assertEqual(triggers["push"], {"branches": ["main"]})
        self.assertNotIn("pull_request_target", triggers)
        for trig in triggers.values():
            if isinstance(trig, dict):
                self.assertNotIn("paths", trig)
                self.assertNotIn("paths-ignore", trig)

        self.assertEqual(doc.get("permissions"), {"contents": "read"})
        jobs = doc["jobs"]
        self.assertEqual(set(jobs.keys()), {"routing", "portable", "native", "check", "release"})

        for name, job in jobs.items():
            serialized = json.dumps(job)
            if name == "release":
                self.assertEqual(job.get("permissions"), {"contents": "write"})
                self.assertEqual(job.get("runs-on"), "macos-15")
            else:
                self.assertEqual(job.get("permissions", {"contents": "read"}), {"contents": "read"})
                self.assertNotIn("secrets.", serialized, f"non-release job {name} must not access secrets")

    def test_check_gate_and_native_wiring(self) -> None:
        doc = load_yaml(WORKFLOW_PATH)
        jobs = doc["jobs"]

        self.assertEqual(jobs["routing"]["runs-on"], "ubuntu-24.04")
        self.assertEqual(jobs["portable"]["runs-on"], "ubuntu-24.04")
        self.assertEqual(jobs["native"]["runs-on"], "macos-15")
        self.assertEqual(jobs["check"]["runs-on"], "ubuntu-24.04")

        self.assertEqual(jobs["check"].get("if"), "always()")
        self.assertEqual(set(jobs["check"]["needs"]), {"routing", "portable", "native"})

        native_needs = jobs["native"]["needs"]
        self.assertEqual(native_needs if isinstance(native_needs, list) else [native_needs], ["routing"])
        native_if = jobs["native"]["if"]

        self.assertTrue(
            eval_gha_expr(
                native_if,
                {
                    "github.event_name": "push",
                    "needs.routing.result": "success",
                    "needs.routing.outputs.route": "native",
                    "needs.routing.outputs.run_native": "true",
                },
            )
        )
        self.assertTrue(
            eval_gha_expr(
                native_if,
                {
                    "github.event_name": "workflow_dispatch",
                    "needs.routing.result": "success",
                    "needs.routing.outputs.route": "native",
                    "needs.routing.outputs.run_native": "true",
                },
            )
        )
        self.assertFalse(
            eval_gha_expr(
                native_if,
                {
                    "github.event_name": "pull_request",
                    "needs.routing.result": "success",
                    "needs.routing.outputs.route": "portable-only",
                    "needs.routing.outputs.run_native": "false",
                },
            )
        )
        self.assertTrue(
            eval_gha_expr(
                native_if,
                {
                    "github.event_name": "pull_request",
                    "needs.routing.result": "success",
                    "needs.routing.outputs.route": "native",
                    "needs.routing.outputs.run_native": "true",
                },
            )
        )
        self.assertTrue(
            eval_gha_expr(
                native_if,
                {
                    "github.event_name": "pull_request",
                    "needs.routing.result": "success",
                    "needs.routing.outputs.route": "",
                    "needs.routing.outputs.run_native": "",
                },
            )
        )
        self.assertFalse(
            eval_gha_expr(
                native_if,
                {
                    "github.event_name": "pull_request",
                    "needs.routing.result": "failure",
                    "needs.routing.outputs.route": "native",
                    "needs.routing.outputs.run_native": "true",
                },
            )
        )

    def test_failed_gate_prevents_release(self) -> None:
        doc = load_yaml(WORKFLOW_PATH)
        release = doc["jobs"]["release"]
        needs = release["needs"]
        self.assertEqual(needs if isinstance(needs, list) else [needs], ["check"])
        self.assertEqual(
            release["concurrency"],
            {"group": "release-main", "cancel-in-progress": False},
        )
        release_if = release["if"]

        gate_proc = run_gate(
            event_name="push",
            routing_result="success",
            routing_route="native",
            routing_run_native="true",
            portable_result="success",
            native_result="cancelled",
        )
        self.assertNotEqual(gate_proc.returncode, 0)
        check_result = "success" if gate_proc.returncode == 0 else "failure"

        self.assertFalse(
            eval_gha_expr(
                release_if,
                {
                    "success()": "false",
                    "needs.check.result": check_result,
                    "github.event_name": "push",
                    "github.ref": "refs/heads/main",
                },
            )
        )
        for bad_ctx in (
            {"success()": "false", "needs.check.result": "cancelled", "github.event_name": "push", "github.ref": "refs/heads/main"},
            {"success()": "false", "needs.check.result": "skipped", "github.event_name": "push", "github.ref": "refs/heads/main"},
            {"success()": "true", "needs.check.result": "success", "github.event_name": "pull_request", "github.ref": "refs/heads/main"},
            {"success()": "true", "needs.check.result": "success", "github.event_name": "push", "github.ref": "refs/heads/feature"},
            {"success()": "true", "needs.check.result": "success", "github.event_name": "workflow_dispatch", "github.ref": "refs/heads/feature"},
        ):
            with self.subTest(bad_ctx=bad_ctx):
                self.assertFalse(eval_gha_expr(release_if, bad_ctx))

        for good_ctx in (
            {"success()": "true", "needs.check.result": "success", "github.event_name": "push", "github.ref": "refs/heads/main"},
            {"success()": "true", "needs.check.result": "success", "github.event_name": "workflow_dispatch", "github.ref": "refs/heads/main"},
        ):
            with self.subTest(good_ctx=good_ctx):
                self.assertTrue(eval_gha_expr(release_if, good_ctx))


if __name__ == "__main__":
    unittest.main(verbosity=2)
