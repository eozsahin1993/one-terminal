# How `one` reaches the setup repo

Tried on 2026-12-28 with a test app on a personal account.

**Can our app make the private setup repo itself, and so get that repo and no other, with nothing to pick? No.** The app has to be installed before it may create a repo, and GitHub's install page doesn't accept an install without a repo.

**Decided by the user: no app. `one` does as chezmoi does**, and syncs with the person's own git. People may not trust a tool that asks for access to their GitHub, and this one never asks.

## How it works instead

Not built or tried yet.

1. The person opens `https://github.com/new?name=one-terminal-live&visibility=private`, which fills in the form, and presses "Create repository".
2. `one init <GitHub name>` finds the repo by its name, as it's always `one-terminal-live`. chezmoi does the same with `dotfiles`. A full git address works too, on GitHub or elsewhere.
3. Any other machine: the same `one init <GitHub name>`.

- `one` runs plain `git`, which signs in the way it already does on that machine: an SSH key, or a login that git has saved. `one` asks for no login or token, and keeps none.
- As in chezmoi, the short name means HTTPS, and an option picks SSH.
- If git can't sign in, `one` says so and how to fix it.

What this gives up: GitHub doesn't hold `one` to one repo, as the person's git login may reach all of theirs. Who wants that limit can use a deploy key: an SSH key that GitHub accepts for one repo only, added by hand for each machine, with "Allow write access" ticked.

## What we saw

| Question | Answer | How we know |
|---|---|---|
| Which permission creates a repo? | "Repository creation", write. "Administration", write, would do too, but isn't needed | GitHub's reply to `POST /user/repos`, and its docs |
| What else does "Repository creation" allow? | Forks, repos from a template and repos in an organization. Not deleting a repo or changing its settings: that's "Administration" | docs |
| Must the app be installed first? | Yes. Signed in but not installed: `403 Resource not accessible by integration` | tried |
| Does the install page make you pick a repo? | Yes. It opens on "All repositories", and with "Only select repositories" it insists on at least one | tried |
| Does an installed app get the repos it creates? | Yes | docs only |
| Does sign-in need a server or client secret? | No, and neither does refreshing. A token lasts 8 hours, a refresh token about six months | tried |

Picking some other repo first would let the app create its own, but gives it a repo that it shouldn't have.

## If an app is wanted after all

It can be held to the one repo if the person makes `one-terminal-live` and picks it by hand when installing. Not tried from start to end.

- **Set it up with** "Contents", write, and "Enable Device Flow". Leave "Expire user authorization tokens" on, as only then is there a refresh token.
- **Check the access**: `GET /user/installations`, then `GET /user/installations/<id>/repositories` for every install in that list. Each `repository_selection` must be `selected`, and the only repo in all of them `one-terminal-live`. This matters, as the page opens on "All repositories".
- **A second machine** should only need to sign in, as the install belongs to the account.

## Sources

- [Permissions required for GitHub Apps](https://docs.github.com/en/rest/authentication/permissions-required-for-github-apps)
- [Choosing permissions for a GitHub App](https://docs.github.com/en/apps/creating-github-apps/registering-a-github-app/choosing-permissions-for-a-github-app)
- [Installing a GitHub App](https://docs.github.com/en/apps/using-github-apps/installing-a-github-app-from-a-third-party)
- [Generating a user access token](https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/generating-a-user-access-token-for-a-github-app)
- [Creating a repository from a link](https://docs.github.com/en/repositories/creating-and-managing-repositories/creating-a-new-repository)
- [chezmoi: quick start](https://www.chezmoi.io/quick-start/) and [`chezmoi init`](https://www.chezmoi.io/reference/commands/init/)
- [Deploy keys](https://docs.github.com/en/authentication/connecting-to-github-with-ssh/managing-deploy-keys)
