# Spec: secrets a drafted tool needs before testing

Part of `chats` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). Builds on [SPEC-chat-attachments.md](SPEC-chat-attachments.md) and [SPEC-secret-resolver.md](SPEC-secret-resolver.md). Canvas: "Chat 8".

## Objective

When the drafter builds a tool that needs credentials, its tests fail without them, and there's nowhere to enter them mid-draft. Tests should wait for the missing secrets, and the chat should offer a way to set them on the spot.

## Behavior

1. **Detection, in graph.** Before running a test, the workbench's test tool collects the secrets every tool the test would call needs, whether the draft created it or it already existed (a user tool, a pack tool): the `${NAME}` references in its `env` with no default, the same rule Dive uses to mark a node's secrets. It resolves them the normal way (environment, then the project's stored value, then the global one). If any are missing it runs nothing and returns a `missing secrets` result listing each name and the tool that needs it. The drafter's prompt tells it to stop on that result and ask, never to work around it.
2. **Where a secret is stored.** Set from a project, it belongs to that project. Set in Global, it's global and applies everywhere unless a project sets its own value for the same name. Values go in the Keychain, never in a file, the thread or the model's context.
3. **Help finding a key.** A tool's `env` entry keeps its current shape but can also be an object with the value and a markdown `description`:
   ```yaml
   env:
     SEARXNG_URL: "${SEARXNG_URL:-https://search.example.com}"
     HUBSPOT_TOKEN:
       value: "${HUBSPOT_TOKEN}"
       description: "HubSpot private app token with `crm.objects.contacts.read`. Create one under [Settings › Private apps](https://app.hubspot.com/private-apps)."
   ```
   A plain string is unchanged, so existing files mean the same thing. `description` is markdown that says what the value is and where to get it, links included; there's no separate link field. Whether a secret is required is still decided by the value (a `${NAME}` with no default). The drafter writes `description` from the docs it reads. Dive renders it as markdown wherever the secret is asked for, including Settings › Secrets. Older graph versions can't read the object form, so this bumps the tool file version, following the repo's rules.
4. **The affordance: a strip above the composer** (canvas option C1). While tests are waiting, a strip sits between the transcript and the composer:
   - a header, "Tests are waiting on N of M secrets";
   - one row per secret the network needs: its name, the tool that needs it, its `description` rendered as markdown, and a Set button (opening the existing secret dialog) or "set" once it has a value;
   - at the bottom, Run tests, enabled only when every secret is set, and Skip testing beside it.
   The strip stays visible however far the transcript scrolls, and goes away once the tests run. The drafted node in the Network view also carries a badge with its count of missing secrets.
5. **Resuming.** Run tests sends the drafter a message that the secrets are set and asks it to test. The drafter doesn't watch the Keychain and start by itself. Testing is all or nothing: a partial run of a network would give a misleading pass.
6. **Skipping tests.** Skip testing is fine. It tells the drafter you're not setting the secrets now; the drafter offers to save and finish the build, and the saved items are marked untested (graph's save already supports saving untested). The missing secrets stay listed in Settings › Secrets with their `description`, so they can be set later.

Out of scope: copying project secrets to global when a network is saved everywhere, and MCP servers that sign in through a browser.

## Design

- **graph** (a PR against `dev/desktop`): the missing-secrets check in the workbench test tool and its result; the drafter prompt rule; the tool file's `env` entries accept `{value, description}` alongside a plain string (with the version bump, migration, fixtures and golden tests the repo requires); `graph secret list` and the secrets listing carry each secret's `description`.
- **ipc / app:** the network attachment view carries, per node, its secrets with name, set state and `description` (extending today's `NodeSecret`), and the attachment carries whether tests are waiting on secrets.
- **ui:** the strip above the composer, provided by the network attachment through the composer plug-in point; the node badge; Settings › Secrets renders each secret's `description` as markdown.

## Success criteria

1. A drafted tool whose env needs an unset secret makes the test stop with a `missing secrets` result instead of failing.
2. The strip lists every secret the test needs, for drafted and existing tools alike, with its `description`; setting them all enables Run tests, and Run tests resumes the test.
3. Skip testing leads to saving the build marked untested.
4. A secret set in a project is stored for that project; in Global, globally.
5. Values never appear in a thread, a file or the model's context.
6. Each repo's tests and lint pass.
