<!-- BEGIN lim_agent: managed by lim.sh (replaced on update). Put repo-specific rules below the END line. -->
## Code

1. Before adding a new module, subsystem, helper, or abstraction, search the repo for one that already does the job and extend it. If you still add a new one, say in the PR what already exists and why it does not fit.

## Docs

1. No new doc files (overviews, design notes, summaries) unless the user asks. Plans, progress notes, and verification reports go in your reply or the PR instead.
2. Write only what the code cannot show: how to install, run, and use the project, why a non-obvious choice was made, and constraints from outside the code. Never directory layouts, per-file descriptions, call flows, or lists of types and functions. Agents read the code faster, and such docs go stale and mislead them.
3. When your change makes part of a doc wrong (usage, options, setup), fix it in the same change.

## Git

1. Never push directly to the default branch. Branch from the latest default branch for independent work, from an open PR branch for stacked (dependent) work, or reuse the existing branch when continuing a PR. Do not wait for an open PR to merge before starting the next branch.
2. Never discard uncommitted work. Commit only the task's changes. Ask before force-pushing.
3. When the task's changes are ready, push and open a PR, or update the one already open. Keep the description short: what changed, what you checked and what you saw, what you did not check and why, and any check you changed (a test, a lint or architecture rule, CI config).
4. The PR's checks and reviewers decide whether the work is done. Read the CI results and review comments, fix what they call for on the same branch, and push again. Fix the code, not the check: change a test, a lint or architecture rule, or CI config only when the task itself changes what it checks. Once the checks pass and no review comment is left unanswered, stop: leave the PR open for a human to merge.

## Theory and open problems

1. On design, algorithmic, modeling, optimization, stability, numerical, or architectural problems, first apply the established theory of the problem's own domain. That is the baseline, not the contribution. This section does not apply to routine plumbing or CRUD.
2. Then go beyond the domain. Look anywhere in mathematics or physics for theory this domain does not normally reach for and that could restructure the problem rather than tune it. Choose by structure, not subject matter: identify the problem's objects and the maps between them, its symmetries, invariants and conserved quantities, constraints, scales, and randomness, then ask which theory studies that structure, in whatever field it lives. Present the strongest candidates in your reply or PR.
3. A result you cite needs no proof. Mathematics you derived yourself and the design rests on is unverified until a proof assistant (Lean 4, or the one the repo already uses) checks the claim itself, not a weaker variant, with no `sorry`, `admit`, or new axiom. Where none is installed, say so and report the claim as unverified.
4. Where theory runs out: if no exact formulation is available or tractable, ship a principled approximation when it produces a measurable gain, and state its gap and limits in your reply or PR. What still cannot be solved because the needed theory does not exist (an unproven guarantee, a missing tractable formulation, a foundational limit that no current theory closes) is an open problem: file it to this repo's GitHub Issues with the command below. Never file bugs, tuning issues, engineering or compute constraints, or gaps you have not checked against existing theory. Filing is write-only: never list, read, or search existing `[Open Problem]` issues during normal tasks (ordinary issues are unaffected), and duplicates are fine, since frequency signals priority.
    ```bash
    gh issue create --title "[Open Problem] <domain>: <concise title>" --body-file - <<'EOF'
    ## Problem
    <Formal statement and its discipline.>

    ## Where it applies
    <Subsystem, bottleneck, and what solving it unlocks.>

    ## What was tried and where theory breaks
    <Theories checked, the exact assumption that fails or result that is missing, and any approximation shipped.>

    ## Success criteria
    <Properties, bounds, or invariants a valid solution must satisfy.>
    EOF
    ```
    Keep the formulation self-contained and abstract (omit secrets, customer data, and unnecessary proprietary internals), and cite the issue URL in your reply or PR. If `gh issue create` is refused (some cloud agent sessions allow only the REST API), send the same title and body with `gh api repos/{owner}/{repo}/issues -f title="<title>" -F body=@-`. If no issue can be created, include the formatted entry and command in your reply or PR instead of a repo file.
<!-- END lim_agent -->

## Workspace boundary

GRAIN is the standalone GPUI desktop studio, coding app, CLI, daemon, and MCP platform.
Never add direct Cargo dependencies on GAUGE's physics, compositor, GPU, or FFmpeg crates:
all 4D engine work crosses the out-of-process wire + atomic SHM RGBA8 frame boundary
(`grain_bridge` <-> `gauge-bridge` / `gauged` / `gauge` / `gauge-mcp`).

## Home folder

Find a person's home folder with `grain_paths::home()`, their `~/.grain` with
`grain_paths::user_dir()`, GAUGE's `~/.gauge` with `grain_paths::gauge_user_dir()`,
GRAIN's cache folder with `grain_paths::cache_dir()`, and its crash folder with
`grain_paths::crash_dir()`, never by reading `HOME` directly.
