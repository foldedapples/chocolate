# Committing (`foldedapples/chocolate`)

Read this before the first commit of a task.

## Identity

- Author and committer are the owner's configured GitHub identity (the account's name and its
  `users.noreply.github.com` address). Set both; a tool's default committer is not acceptable.
  `git log -1 --format='%an <%ae> | %cn <%ce>'` shows them.
- No AI tool's name as author, committer or co-author. No `Co-Authored-By` for an assistant, no
  session trailer, no session link, no "generated with" line: in commits, PR titles and bodies,
  release notes, changelog, code comments, logs and packaged files.
- Human credit is kept exactly: an upstream commit keeps its author and its human
  `Co-authored-by` lines when cherry-picked or merged; `LICENSE`, `NOTICE` and everything under
  `third_party/` keep their notices.

## Nothing private

Never in a commit, PR, release note, log or artifact: prompts or transcripts, tokens, keys or
passwords, the owner's e-mail or real name, machine paths that name a user or a session
(`C:\Users\<name>`, a home or temp folder), internal hostnames. Examples in tests use made-up
names (`C:\Users\me`).

## Before every push

1. `git diff --cached` (or `git show` for each new commit): read all of it. Look for the list
   above and for files that should not be there (binaries, archives, dumps).
2. `git log origin/main..HEAD --format='%an <%ae> | %cn <%ce>%n%B'`: identity right, no trailers
   or links of the kinds above.
3. Then push the task's branch and open or update its pull request.

GitHub secret scanning and push protection are on for the repository; a blocked push means a
secret is in the commits: remove it from them (do not bypass), and tell the owner so the
credential is revoked first if it ever left the machine.

## Workflows

Top-level `permissions:` is read-only. A job that publishes (the Release job) asks for
`contents: write` itself. New secrets, tokens or wider permissions need the owner.

## Old history

Commits published before this rule carry assistant co-author and session trailers. They are
left as they are: rewriting them changes every later commit's id, detaches tags and releases
from `main`, breaks open pull requests and every clone and fork. It is done only with the
owner's written approval of a specific plan, never as a side effect of other work.
