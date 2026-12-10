# Pushing Rustix to GitHub

This repository is a complete git history: 20 commits, one per phrase.
To publish it under your account:

```sh
cd rustix-os
git remote add origin https://github.com/<your-username>/rustix-os.git
git push -u origin main
git tag v0.1.0
git push origin v0.1.0
```

Or create the empty repo first with `gh` (if you use the GitHub CLI):

```sh
gh repo create rustix-os --public --source . --push
```

## Two rules that matter more than the commands

1. **Never commit a personal access token.** If you ever need CI secrets,
   put them in GitHub repo *Settings → Secrets and variables → Actions*,
   not in files. If a token ever lands in a commit, consider the repo
   compromised: revoke the token immediately (GitHub → Settings →
   Developer settings → Personal access tokens) and rewrite history.
2. **Revoke any token you have pasted into a chat.** A token pasted in
   plaintext must be treated as leaked, even if the chat is "private".

## What CI will run

`.github/workflows/ci.yml` (added in phrase 20) installs the nightly
toolchain, QEMU, and bootimage, then runs the on-metal test suite
(`cargo test`) and a release bootimage build on every push. No secrets are
required for that — it needs nothing but public infrastructure.
