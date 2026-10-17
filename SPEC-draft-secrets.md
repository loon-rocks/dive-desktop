# Spec: secrets a drafted tool needs before testing

Part of `chats` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). Builds on [SPEC-chat-attachments.md](SPEC-chat-attachments.md) and [SPEC-secret-resolver.md](SPEC-secret-resolver.md). Canvas: "Chat 8".

## Objective

When the drafter builds a tool that needs credentials, its tests fail without them, and there's nowhere to enter them mid-draft. Tests should wait for the missing secrets, and the chat should offer a way to set them on the spot.

## Behavior

1. **Detection, in graph.** Before running a test, the workbench's test tool collects the secrets each tool in the network needs: the `${NAME}` references in its `env` with no default, the same rule Dive uses to mark a node's secrets. It resolves them the normal way (environment, then the project's stored value, then the global one). If any are missing it runs nothing and returns a `missing secrets` result listing each name and the tool that needs it. The drafter's prompt tells it to stop on that result and ask, never to work around it.
2. **Where a secret is stored.** Set from a project, it belongs to that project. Set in Global, it's global and applies everywhere unless a project sets its own value for the same name. Values go in the Keychain, never in a file, the thread or the model's context.
3. **Help finding a key.** A tool's definition can carry, beside each secret name, a one-line note and a link for getting it (e.g. "HubSpot private app token" and the settings page that issues it). The drafter fills them in from the docs it reads. They show wherever the secret is asked for, including Settings › Secrets. This is a tool file format change in graph, so it bumps the tool file version.
4. **The affordance: a strip above the composer** (canvas option C1). While tests are waiting, a strip sits between the transcript and the composer:
   - a header, "Tests are waiting on N of M secrets";
   - one row per secret the network needs: its name, the tool that needs it, the note and link, and a Set button (opening the existing secret dialog) or "set" once it has a value;
   - Run tests at the bottom, enabled only when every secret is set.
   The strip stays visible however far the transcript scrolls, and goes away once the tests run. The drafted node in the Network view also carries a badge with its count of missing secrets.
5. **Resuming.** Run tests sends the drafter a message that the secrets are set and asks it to test. The drafter doesn't watch the Keychain and start by itself.

## Design

- **graph** (a PR against `dev/desktop`): the missing-secrets check in the workbench test tool and its result; the drafter prompt rule; the tool file's secret note and link (with the version bump, migration, fixtures and golden tests the repo requires); `graph secret list` and the secrets listing carry the note and link.
- **ipc / app:** the network attachment view carries, per node, its secrets with name, set state, note and link (extending today's `NodeSecret`), and the attachment carries whether tests are waiting on secrets.
- **ui:** the strip above the composer, provided by the network attachment through the composer plug-in point; the node badge; Settings › Secrets shows the note and link.

## Success criteria

1. A drafted tool whose env needs an unset secret makes the test stop with a `missing secrets` result instead of failing.
2. The strip lists every needed secret with its note and link; setting them all enables Run tests, and Run tests resumes the test.
3. A secret set in a project is stored for that project; in Global, globally.
4. Values never appear in a thread, a file or the model's context.
5. Each repo's tests and lint pass.
