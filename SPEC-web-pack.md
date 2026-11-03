# Spec: the web pack, so the drafter can read the web

Part of `packs` and `chats` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md).

## Objective

The drafting agents write tools against services they only know from memory, so endpoints, parameters, auth and response shapes come out wrong. Give them web search and page fetch, mainly to read API docs, with no setup on a fresh install.

A pack is a pack: no special code in Dive. The tools live in a `web` pack in the `loon-rocks/packs` registry, installed and removed like any other.

## Behavior

1. **The `web` pack** in `loon-rocks/packs/web` has two exec tools:
   - `search`: a web search returning JSON results (title, URL, snippet). It uses SearXNG when `SEARXNG_URL` is set, the Brave Search API when `BRAVE_API_KEY` is set, and Brave's public results page otherwise, so it works with no key or server.
   - `fetch`: fetches one URL and returns it as markdown with its title, trimmed to a size limit (with a flag saying it was trimmed). It converts the whole page, keeping headings, code and tables; when the page has a `<main>` or `<article>` element it keeps only that, dropping site navigation. It does not use reader-mode extraction, which drops API parameter and option names (seen on Stripe's and Ghostty's reference pages).
2. **One binary.** Both tools run a small Rust binary written for the pack (`web search …`, `web fetch …`), built from source in `loon-rocks/packs/web/src` using ordinary open-source crates for HTTP and HTML-to-markdown. Release CI builds it for macOS (Apple Silicon, Intel) and Linux (x86-64, ARM) and commits the binaries into `web/bin/` on the release tag, so installing stays a plain checkout and the lock hash covers them. A small bash wrapper picks the binary for the machine. Nothing else needs installing.
3. **Agents.** `network_drafter`, `tool_drafter`, `plan_drafter`, `agent_drafter`, `plan_editor` and `chat` list the pack's two tools. `front_desk` doesn't. When the pack isn't installed, those agents run without them; an agent naming a tool that doesn't exist must still load.
4. **Installing.** Dive installs the pack globally on a fresh install, through the normal pack install, and records that it did. An upgrade never installs it again, so removing it sticks.

## Open questions for the build

- How an exec tool finds files in its own pack folder (the binaries). If graph doesn't tell it, graph gains that (e.g. an environment variable with the pack's directory), as a general pack feature.
- Whether graph already tolerates an agent naming a missing tool.

## Success criteria

1. On a fresh install, the drafter can search for a service's API docs and read the page, with no key, server or extra install.
2. `fetch` on Stripe's create-customer reference keeps every parameter name; on Ghostty's config reference it keeps every option heading.
3. Setting `SEARXNG_URL` or `BRAVE_API_KEY` switches search to that backend.
4. Removing the pack leaves the built-in agents working without web access, and an upgrade doesn't bring it back.
5. Each repo's tests and lint pass; the pack passes `graph pack test`.
