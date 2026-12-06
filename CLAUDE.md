# OpenRAGE

Rust workspace: a browser, viewer and CLI for RAGE game archives (GTA IV, GTA V, RDR2, GTA VI formats).
This checkout is the fork `zcumberland/openRAGE` (`origin`); upstream is `Two-Play/openRAGE`.

**Everything happens on `zcumberland/openRAGE`. Nothing goes to upstream:** no issues, no pull requests,
no comments, no pushes there. `gh` in a fork tends to pick the parent repository, so pass
`--repo zcumberland/openRAGE` to every `gh issue` and `gh pr` command (`gh pr create` also needs
`--base develop`).

## Layout

- `crates/openrage-app`: application logic shared by the GUI and the CLI
- `crates/openrage-gui`: Slint GUI (`ui/*.slint`), `crates/openrage-cli`: command line
- `crates/rage-*`: format, archive, crypto, index and resource libraries
- `crates/openrage-plugins`, `plugins/`: plugin host, SDK and examples (own workspace, wasm32-wasip2)
- `docs/`: format notes and developer documentation

## Checks before a branch is done

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
```

Changes under `plugins/` also need `cargo test --manifest-path plugins/Cargo.toml`.
A new dependency must pass `cargo deny check licenses`.

## Workflow for every change

1. **Issue first.** Every change, todo and bug found along the way gets an issue on `zcumberland/openRAGE`
   before work starts. A todo is never left only in code or in chat: open the issue, and a `TODO` comment in code
   names its number. Label the issue (`bug`, `enhancement`, `documentation`, `accessibility`).
2. **Own branch.** One change per branch, cut from `develop`, named after its label and the change:

   | Label | Branch |
   |---|---|
   | `bug` | `fix/<short-name>` |
   | `enhancement` | `feat/<short-name>` |
   | `documentation` | `docs/<short-name>` |

   Never commit a change directly on `develop` or `bench`.
3. **Document it.** The commit message and the pull request say what changed and why, and link the issue
   (`Fixes #123`). Update `docs/` when a format finding or developer-facing behaviour changes, and note in the
   pull request when the website documentation needs a change.
4. **Checks pass** (see above).
5. **Into `bench`.** Merge the branch into `bench` (`git merge --no-ff <branch>`), so all open changes are
   tested together. `bench` is never merged into `develop` and never the source of a pull request.
6. **Pull request against the fork's `develop`**, from the branch itself, with the label of its issue. It
   stays open until the user says the change goes into `develop`; the open pull requests are the list of
   what is pending. Do not merge or close them unasked.
7. **Keep the branch until the change is upstream.** A branch is deleted (locally and on `origin`) only
   once its change is in upstream's `develop` (`Two-Play/openRAGE`), not when it is merged into this fork's
   `develop`: the user sends the change upstream from that branch. Check by reading upstream
   (`git ls-remote` or a fetch of its URL; reading is fine, nothing is sent). When in doubt, keep it.

`bench` takes `develop` regularly (`git merge develop`), so it stays `develop` plus all open branches.

## Commits and pull requests

- Message: `Area: what is now true`, e.g. `Preview: the picture of the file before stays until the next one is there`.
- Every commit is signed off (`git commit -s`); the DCO check requires it.
- Pull requests use `.github/pull_request_template.md` and target `develop`; `main` only takes releases.
- One change per pull request.

### Pull request descriptions can be pasted upstream

The user sends changes upstream himself, by copying the pull request's title and description. Write every
new one so that it can be pasted there as it is:

- Bring the branch up to `develop` before opening the pull request, so it merges without conflicts.
- The title and everything from `## What does this change?` to the end of `## Checklist` must make sense to
  a reader who knows only upstream: no numbers of this fork's issues or pull requests (the same number is
  something else upstream), no `bench`, no word about the fork or its workflow. Name another change by its
  title, not its number.
- Say what was tested, on which system, and what was not tested. Describe a known failure in words
  ("fails on `develop` as well: …"), not by a fork issue number.
- Everything that belongs to this fork goes below the checklist, in a last section that is left out when
  pasting:

  ```markdown
  ---
  ## Fork notes (not for upstream)

  Fixes #123
  - merged into `bench` on …
  - replaces #45
  ```

- A change that only makes sense on this fork (this file, the workflow) says "Fork only: not for upstream"
  in the first line of its description.

## Never commit

Game files, executables, encryption keys, extracted assets, or code decompiled from a game or a closed-source
tool. Findings about a format's layout are fine, described in our own words. Code from other projects needs a
compatible licence and an entry in `NOTICE.md`.

Licences by part: GPL-3.0-only everywhere, except `crates/rage-tfit2` (AGPL-3.0-only) and the plugin
interface and SDK (`crates/openrage-plugins/wit`, `plugins/`: MIT OR Apache-2.0).

## Code conventions

- Tests are named as sentences that say what holds (`the_favourites_of_openiv_are_imported_once`).
- Doc comments say what a thing is or does for its caller; inline comments only for a reason the code cannot show.
- GUI tests run headless through `test_env`; they must not depend on the machine (drives, installed games, `LOCALAPPDATA`).
