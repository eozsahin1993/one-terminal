# Access to one repo with a GitHub App

Tried on 2026-12-28 with a test app on a personal account.

**Can our app make the private setup repo itself, and so get that repo and no other, with nothing to pick? No.** The app has to be installed before it may create a repo, and GitHub's install page doesn't accept an install without a repo.

**Recommendation: the fallback.** The person makes `one-terminal-live`, picks it once by hand, and `one` checks that it got no more.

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

## The fallback

Not tried from start to end yet.

The app needs one permission, "Contents", write ("Metadata", read, comes with it), and "Enable Device Flow". Leave "Expire user authorization tokens" on, as only then is there a refresh token. Without "Repository creation" it can't make repos at all.

What a person does, on the first machine:

1. Open `https://github.com/new?name=one-terminal-live&visibility=private`, which fills in the form, and press "Create repository".
2. Open the app's install page, `https://github.com/apps/<app>/installations/new`. Choose "Only select repositories", pick `one-terminal-live`, press "Install".
3. Open `https://github.com/login/device`, enter the code that `one` shows, press "Authorize".

That's about six clicks and one code. GitHub may also ask for the password. On a second machine only step 3 should be needed, as the install belongs to the account and not to the machine.

What `one` does:

- **Checks the access**: `GET /user/installations`, then `GET /user/installations/<id>/repositories` for every install in that list, as the app may also be in an organization. Each `repository_selection` must be `selected`, and the only repo in all of them the person's own `one-terminal-live`. If not, it stops and says how to fix it. This matters, because the page opens on "All repositories".
- **Refreshes the token**: with the refresh token, which GitHub replaces each time, so the six months start again. A machine that goes longer without a refresh needs step 3 again.

Still to decide: where the tokens are kept, and how this fits with `one init` going through `gh`, as [decisions.md](decisions.md) has it.

## Sources

- [Permissions required for GitHub Apps](https://docs.github.com/en/rest/authentication/permissions-required-for-github-apps)
- [Choosing permissions for a GitHub App](https://docs.github.com/en/apps/creating-github-apps/registering-a-github-app/choosing-permissions-for-a-github-app)
- [Installing a GitHub App](https://docs.github.com/en/apps/using-github-apps/installing-a-github-app-from-a-third-party)
- [Generating a user access token](https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/generating-a-user-access-token-for-a-github-app)
- [Creating a repository from a link](https://docs.github.com/en/repositories/creating-and-managing-repositories/creating-a-new-repository)
