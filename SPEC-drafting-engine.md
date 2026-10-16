# Spec: drafting-engine

Module `drafting-engine` from [CAPABILITY-MAP.md](CAPABILITY-MAP.md). Implemented in the graph repo against `dev/desktop`, in the workbench engine in graph-runtime (`crates/graph-runtime/src/workbench/`). Rewritten 2026-10-15 around a drafting architect, from an interview with Tyler.

## Objective

All drafting goes through one architect agent, `network_drafter`. It works the way the interview-me skill does, then designs before anything is built:

1. **Interview.** One question at a time, each with its guess, and a confidence number that rises as the problem and the solution get fleshed out. It stops when it can predict the user's next answers.
2. **Restate.** Outcome, success, constraint and out of scope, confirmed with an explicit yes.
3. **Sketch.** A design of the whole network: every node (tool, plan, agent), its job, its model role, the edges between nodes, and the design principles each one applies.
4. **Push back.** When the user asks for something wasteful, the architect argues once for a concrete better design, then builds what the user chooses.
5. **Feedback.** Until the user says to build, they change the sketch in chat. The architect handles feedback the way it interviews:
   - A change inside the confirmed restate is applied with `set_sketch` and explained in a line.
   - A change it can't settle, or one that contradicts the restate (adding something that was out of scope), sends it back to questions, one at a time with its guess, while its confidence recovers.
   - It confirms the changed restate line before it re-sketches.
   - The pushback rule still applies to every change.

   There is no Adjust button: changes happen only in chat.
6. **Build.** It calls the tool, plan and agent drafters as subagents, one per node, each from its slice of the sketch.
7. **Validate.** It test-runs the unsaved network and fixes or re-delegates what fails.
8. **Save.** The user saves the network from the draft pane.

A single tool is a network of one node, so it gets the same interview, scaled down by the confidence rule. A clear request may take one question or none.

The goal is that problems get narrower before they get built, and that what gets built is efficient: small models, decision models and composition first, a large model stuffed with tools last.

## Design principles (the architect's prompt)

The architect designs for efficiency, speed and cost, and says in the sketch which principle each node applies:

- **Compose.** Break the work into plans that call plans, so each piece can be tested and optimized alone.
- **Smallest model that does the job.** Each node gets a model role, and the default is the cheapest role that can do it. A large model needs a reason written in the sketch.
- **Decide, don't chat.** Use `decide` gates and the `decider` role for classification and branching instead of an agent turn.
- **Route.** Use `route` to send each case down its own cheap path instead of one general path.
- **Map/reduce instead of a big context.** A job that would need a large model over a large input becomes a `map` over a small model and a `reduce` (or a `reduce` alone) that folds the results.
- **Concurrency.** Independent items run in parallel, using `map` concurrency and `filter` `infer` concurrency.
- **Prune context.** Each step gets only the fields it reads; reshape or summarize before passing data on.
- **Plans before agents.** Use a plan when the steps are known, and an agent only when the path really depends on the conversation.

Measuring efficiency is out of scope here. The architect follows the principles; it does not run baselines or compare costs. Testing and optimization agents come later, as members of the network.

## Agents

### network_drafter (new)

- **Model:** `chat`.
- **Tools:**
  - `plan__search_tools`
  - `workbench__set_sketch`
  - `workbench__test_network`
  - `workbench__save_network`
  - `workbench__discard_artifact`
  - `workbench__list_artifacts`
- **Subagents:** `tool_drafter`, `plan_drafter`, `agent_drafter`.
- **Handoffs:** none. It holds the conversation from the interview to the save.
- **Prompt:** the interview rules, the restate format and the design principles above.
- **Pushing back:** it pushes back once with a spelled-out alternative (nodes, model roles, rough call count), then builds what the user chose without raising it again.
- **Building:** it delegates nodes in dependency order, one at a time, in this first cut:
  1. tools;
  2. plans;
  3. leaf agents;
  4. the agents that call them.
- **Gaps:** when a subagent returns `questions`, the sketch had a gap. The architect asks the user, updates the sketch and calls the drafter again.

### Kind drafters become builders

`tool_drafter`, `plan_drafter` and `agent_drafter` become builders. Each gets:
- an `input_schema`: the node from the sketch, plus the restate's constraints and out-of-scope lines;
- an `output_schema`: `{ name, kind, status, problems, questions }`.

They never interview, push back, ask the user or save. Each one drafts its node into the draft list with `workbench__set_artifact` (now keyed by node), tests it where its kind allows, and returns. When the node can't be built without a decision the sketch doesn't make, it returns `questions` instead of guessing.

What each builder does:
- **tool_drafter:** keeps `workbench__try_artifact`. The run approval form still reaches the user through the UI interlocutor, because tool runs have side effects. Secrets still come only through that form.
- **plan_drafter:** keeps `plan__compose_plan`. Its goal sentence comes from the sketch, with the values the sketch settled spelled out, so compose_plan's guessed-value form should rarely fire. When it fires, it reaches the user as today. The routing parts of plan_drafter go away: loading, handing to plan_editor, and handing to tool_drafter or agent_drafter.
- **agent_drafter:** drafts agent files whose tools, subagents and handoffs name nodes from the sketch. Names of nodes that aren't drafted yet are accepted while a sketch exists (stubs).

The drafters lose their handoffs and `transfer_back` paths. The `handoff_guard` park-and-restore for agent→tool goes away with them.

### front_desk

front_desk hands every request to build something new to `network_drafter`. Requests to edit an existing plan still go to `plan_drafter`, then `plan_loader` and `plan_editor`, as today. See Decide 2 for existing tools and agents.

## Engine gaps

1. **The draft pane holds one artifact.**
   - It becomes the network draft: the sketch plus an ordered list of nodes, each with:
     - a kind (agent, plan or tool);
     - a status: `sketched`, `drafting`, `drafted`, `testing`, `ready` or `failed`;
     - its YAML and its problems.
   - The draft list lives with the thread, so leaving and reopening the thread restores it.
2. **No sketch.**
   - `workbench__set_sketch` replaces the whole sketch, the same way `set_artifact` replaces the whole file. It holds:
     - the restate (outcome, success, constraint, out of scope);
     - the nodes (name, kind, job, model role, principles applied);
     - the edges (handoff, subagent, calls).
   - Setting it adds `sketched` nodes to the list and drops nodes that are no longer in it, unless they're drafted. The architect is told about those.
3. **Builders can't run as subagents of a drafting flow.**
   - The three drafters get `input_schema`/`output_schema` and builder prompts.
   - `workbench__set_artifact` takes the node name, so several drafts can coexist.
   - A subagent's `set_artifact` calls update the shared draft list, and the UI sees each update as it happens.
4. **Forward references.** While a sketch exists, agent and plan validation accepts references to sketched nodes and shows them as stubs. `workbench__save_network` refuses while any reference is still a stub.
5. **No test of an unsaved network.**
   - `workbench__test_network` runs one conversation turn, or one plan run, over the drafted nodes. It uses a temporary `AgentSet` and a `Drafted` overlay layered over the real catalog.
   - It runs each agent on its own `model` role, never a cheaper one, because a test on another model says nothing about how the agent behaves.
   - It reports which nodes ran, the handoffs and subagent calls taken, and the result. A failing node is marked `failed`.
6. **No network save.**
   - `workbench__save_network` writes every drafted node in dependency order: tools, plans, then agents.
   - It asks once whether to save to this project or everywhere, through the confirmation form.

## Desktop side

Chats gains drafting mode with the network draft in the right pane, built from ds `DraftRow`s:
- the sketch, as a small network diagram using the design system's node states;
- the node list with each node's status;
- the YAML of the selected node;
- Save network and Discard.

A subagent run by a builder shows as a collapsed subagent block in the chat, like any other subagent run. The interview is ordinary chat: the architect's guess and confidence are part of its message text.

## Status

Built on 2026-10-15 in graph #197, #199 and #200, plus the Loon Dive pane on `dev/polish`.

What changed from this spec:
- Builders run in parallel in one round. The sketch gives every node its interface (`takes`, `returns`), and a plan node's job lists its steps.
- The plan builder writes plan YAML directly instead of running `compose_plan`.
- Builders use a new `drafter` model role, which falls back to `chat`.
- The interview and the design comparison each have a tool that ends the architect's turn:
  - `workbench__set_interview`: reply, confidence, missing, question with guess, and facts;
  - `workbench__propose_designs`.
- Draft sessions are saved as threads. Reopening one rebuilds the network by replaying its recorded tool calls, so the store format is unchanged.
- `workbench__save_network` takes `scope` (project or everywhere) and `skip`.

The network-drafting eval is `.graph/evals/network` in graph. With the architect on Sonnet 5.5 and builders on Haiku 5.5:
- Drafting takes a median of about 9s, from "build it" to every node drafted.
- Test time depends on what the network does at run time: 4–46s.

## Success criteria

- In the desktop app, "something that tells the team what changed since the last release, and flags anything risky" leads to:
  1. an interview that narrows it, for example to the CHANGELOG plus the git log, with Slack posting out of scope;
  2. a confirmed restate;
  3. a sketch that uses small models where it can and says why;
  4. builders drafting each node without the user talking to them;
  5. a test run that passes;
  6. one Save network.

  `graph agent list` and `graph plan list` then show the new items.
- Asking for "one agent on the biggest model with all the GitHub tools" gets one pushback with a concrete smaller design. Insisting gets the design that was asked for.
- A request for a single tool gets an interview of at most a question or two, then a draft.
- The workbench TUI keeps working, with screenshot tests updated where the pane now lists several drafts.

## Decide

1. **When drafts save.** All at once with Save network (this spec's assumption), as each node passes, or tools at once and agents together. The wireframes are on the canvas under "Network drafting · when drafts save".
2. **Changing an existing tool or agent.** Does it go through the architect too (a one-node sketch around the existing file), or straight to the builder, the way plan edits go to plan_editor today?
3. **The global drafters.** graph-core's `tool_drafter` and `agent_drafter` (used in `graph chat`) stay as they are in this cut. Should `graph chat` get the architect, and those copies go away?
