# The cut-over: the steps that make next the main branch

This file is the plan for the day `next` replaces `main`. Section 10 of the specification
(`docs/spec/10-migration.md` §12) decides what the cut-over is and when it may happen; this file
writes out the steps in the order they are taken, what each touches on GitHub, and what happens to
every other branch. Nothing here has been done yet: no branch has moved, the triggers of
`.github/workflows/check.yml` still name `next`, and the one tag these steps need already exists.

## 1. Before the day

The cut-over waits for every condition of 10 §12: no `todo!()` in any crate, every mapping row
done, every parity row accounted for, no `on_main` table in the crypto manifest, and the parity
checks on the hardware passed. Until then `next` stays the branch work lands on, and `main` stays
at `d89dde5de`.

### 1.1 The tag that keeps main's history

`main` is frozen at `d89dde5de` (2026-11-26). `next` shares no history with it, so once the branch
`main` is replaced, no branch holds that commit or anything before it. The published audit replies
link `main`'s commits, and the documents, the decisions and the specification cite `main`'s paths
(MG1), so that history has to stay reachable.

It is kept by the tag `history/main-2026-11`, which is already on GitHub: an annotated tag, signed,
GitHub shows its signature as verified, and it peels to `d89dde5de2555f3bdd04019bee1cbe95344aa3c0`.
No new tag is needed for `main` itself. Checked on GitHub's compare view on 2026-12-08:

- every release tag, `v0.1.3` to `v0.1.10` and `v0.2.0`, is an ancestor of `d89dde5de`, so `v0.1.8`
  and the rest stay reachable through the tag as well as by their own names;
- `history/docs-2026-11`, the tag of `main`'s deleted documents, stays as it is.

A commit that an audit reply links is kept only if it is an ancestor of the tag. A reply written
against a branch that never reached `main` would lose its commit when that branch is deleted, so
§3's step 1 checks each linked commit before any branch is removed.

### 1.2 What the check reads after the swap

`tools/lint-docs.py` (rule 2), `tools/migration.py` and `docs/crypto/check.py` read `main`'s tree
at `d89dde5de`. GitHub's checkout with `fetch-depth: 0` fetches tags, so the check keeps finding
the commit through the tag once no branch holds it. `tools/migration.py` goes with the cut-over
change; the other two keep reading the tag, because the records keep citing `main`'s paths.

### 1.3 The documents put in order

The last change before the day puts `docs/` in its lasting order, so that after the swap it reads
as one product's documents rather than a migration's:

- `docs/plan/`, `docs/migration/` and section 10 of `docs/spec/` (the migration method) move to
  `docs/history/`. Section 10's file keeps its heading and one line naming where it went, as
  `docs/history/`'s rule asks, so a cited section number still resolves; every other citation of
  them is rewritten or cites history.
- The top-level documents are grouped into folders by area. Which folders, and where each
  document goes, is decided in that change and shown in `docs/README.md`; every link and
  citation is rewritten in the same change.

`lint-docs` and `docs-index.py check` pass on the result.

## 2. The steps on the day

1. **The cut-over change, on `next`.** One change, as 10 §12 decides: `docs/plan/` and
   `docs/migration/` move to `docs/history/` with sections 09 and 10 of the specification (DOC4);
   `docs/spec/README.md` keeps those two sections' lines and names where they went;
   `docs/README.md`'s lines change with them (DOC1); `tools/migration.py` and its recipe,
   `lint-migration`, are deleted, with that recipe's line in `docs/DEVELOPING.md` and its choice in
   `.github/workflows/targeted.yml`. The same change makes the workflows name both branches:
   - `check.yml`: `on.push.branches` and `on.pull_request.branches` become `[main, next]`;
   - `check.yml` and `.github/actions/save-deps/action.yml`: each condition
     `github.ref == 'refs/heads/next'` that guards writing the cache becomes
     `github.ref == 'refs/heads/main'`, and the comments that say "a push to next" say main;
   - `check.yml`'s lint job: the step "A local next to compare with" becomes "A local main to
     compare with" and makes a local `main`;
   - `tools/impact.py`: its default range becomes the merge base of `main` and `HEAD` (it tries
     `main`, then `origin/main`), and its help text says so;
   - the parity report job, once it is on `next`, is deleted with `tools/migration.py`, because
     the parity entries it reports move to `docs/history/` and nothing reads them after.

   Both branch names stay in the triggers for this one change because a pull request's run is
   chosen by its base branch: the change itself is a pull request into `next`, and the first push
   to `main` after the swap has to run the check too.
2. **The check passes on that change.** It runs on its pull request into `next`, as every change
   does, and is merged into `next`.
3. **The branch `main` is set to `next`'s tip.** The two share no history, so this replaces the
   branch and does not merge it: a forced update of `main` to the commit `next` points at. GitHub
   refuses that while a rule on `main` forbids forced updates, so the person who owns the
   repository lifts that rule for this one update and puts it back straight after. `main` stays
   GitHub's default branch; nothing about the default changes.
4. **The check runs on `main`.** The forced update is a push to `main`, which the triggers of step
   1 now cover; that run is the first to write the cache under `main`. Its `before` is `main`'s old
   tip, which is not an ancestor of the new one, so the lint job falls back to its default range.
5. **The triggers drop `next`.** A second change, now a pull request into `main`: `check.yml`'s
   branch lists become `[main]`, and nothing else in `.github/` names `next`. From here every change
   is a pull request into `main`.
6. **The branch `next` is deleted** once that change is merged and its check has passed on `main`.
   `next`'s tip is `main`'s ancestor by then, so deleting it loses nothing.

### 2.1 The workflows run by hand

`.github/workflows/targeted.yml` and `.github/workflows/fuzz.yml` start only by hand. GitHub offers
a workflow to run by hand when a file of that name is on the default branch, and `main`'s frozen
tree has both, so until the swap they can be started on `next` by naming `next` as the branch, and
the run uses `next`'s own file. After the swap `main` holds `next`'s versions and they are started
on `main`. Neither names a branch, so neither changes at the cut-over.

## 3. What happens to the other branches

Read from GitHub's compare view on 2026-12-08. Branches fall into three groups, and each group is
handled the same way.

| Group | What they hold | What happens |
|---|---|---|
| Branches from `main`'s history: the `ci/` branches (the CI train and the agents' working branches, 18 in all) and one fuzzing branch | Commits on `main`'s line. The fuzzing branch is behind `d89dde5de` and holds nothing of its own; the train is 15 commits ahead of it; each agent branch has 1 to 34 commits of its own and is behind `main` | Deleted after step 1 below. Work on them that never reached `main` is not carried: `next` is made from `main` at the tag (10 §1), not from these branches |
| Branches from `next`'s history: the earlier `next-` working branches, one spec-review branch, one thread branch, and the `duet/` branches | Work for `next`. The thread branch is behind `next` and holds nothing of its own; each other one has commits of its own, 1 to 24, on an older `next` | Merged into `next` or closed before the cut-over change is made, as any work for `next` is. What is still open on the day is rebased onto `main` after step 3, since `main` is then `next` |
| `main` and `next` | The two lines | `main` is replaced (§2 step 3); `next` is deleted (§2 step 6) |

The steps for the branches, after §2 step 6:

1. **Check the audit replies' commits.** For each commit a published audit reply links, confirm it
   is an ancestor of the tag (`git merge-base --is-ancestor` with `history/main-2026-11`). If one is
   not, it sits on one of the branches above: tag it `history/audit-` and its short hash before
   that branch is deleted, and name the new tag in this file.
2. **Delete the branches from `main`'s history.** Their commits are either `main`'s, kept by the
   tag, or work 10 §3 does not carry.
3. **Delete the branches from `next`'s history** once each is merged or closed.
4. **Keep every tag.** The release tags, the two `history/` tags and any tag step 1 adds are never
   deleted or moved.

## 4. What not to do

- Do not merge `main` into `next` or `next` into `main`: they share no history, and a merge would
  join two unrelated trees.
- Do not delete or move `history/main-2026-11`: every check that reads `main`'s tree fails without
  it (MG1).
- Do not drop `next` from the triggers in the cut-over change itself: that change's own pull request
  would then run no check.
- Do not delete a branch from `main`'s history before §3's step 1, because an audit reply may link
  one of its commits.
