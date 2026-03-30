# git-poly

[![Rust](https://img.shields.io/badge/Rust-1.75+-orange.svg)](https://www.rust-lang.org)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

> **Polyrepo workflow tool - submodule management made easy.**

`git-poly` is a command-line tool that simplifies managing multiple git repositories (polyrepos). It provides parallel execution for common git operations across all your submodules, significantly speeding up your workflow.

## Features

- 🚀 **Parallel Execution** - Run git operations on all repos simultaneously
- 🔄 **Atomic Operations** - Commit in all repos before pushing (ACP)
- 📊 **Unified View** - See status, diffs, and logs across all repos at once
- 🎯 **Git-Like Interface** - Commands mirror standard git operations
- ⚡ **Fast** - Written in Rust for maximum performance

## Installation

### From Source (Cargo)

```bash
git clone https://github.com/yourname/git-poly.git
cd git-poly
cargo install --path .
```

### Binary

Download pre-built binaries from [Releases](https://github.com/yourname/git-poly/releases) (coming soon).

## Quick Start

```bash
# Navigate to your polyrepo (must have .gitmodules or standard layout)
cd /path/to/your/project

# View status of all repos
git poly status

# Fetch all remotes in parallel
git poly fetch

# Pull updates across all repos
git poly pull

# Atomic commit and push
git poly acp "feat: update all submodules"
```

## Commands

| Command | Description |
|---------|-------------|
| `status` | Show branch and status for all repos |
| `fetch` | Fetch all remotes in parallel |
| `pull [branch]` | Pull current branch in all repos |
| `push [branch]` | Push all repos in parallel |
| `add` | Stage all changes in all repos |
| `commit <msg>` | Commit staged changes in all repos |
| `acp <msg>` | **Atomic** add-commit-push (all commit first, then all push) |
| `diff` | Show diff summary across all repos |
| `log [-n N]` | Show recent commits (default: 5 per repo) |
| `switch <branch>` | Switch all repos to branch (`-c` to create) |

## Usage Examples

### Daily Workflow

```bash
# Start of day - sync everything
git poly fetch
git poly pull

# Make changes, then stage and commit
git poly add
git poly commit "feat: implement new feature"

# Or use atomic ACP (safer for multi-repo)
git poly acp "feat: cross-repo update"
```

### Branch Management

```bash
# Switch all repos to main
git poly switch main

# Create and switch to new feature branch
git poly switch feature/new-thing -c

# Check status before push
git poly status
git poly diff
```

## Performance

### Before (Sequential)
```bash
# 4 repos × 3s each = 12s
cd repo1 && git fetch && cd ..
cd repo2 && git fetch && cd ..
cd repo3 && git fetch && cd ..
cd repo4 && git fetch && cd ..
```

### After (Parallel)
```bash
# ~3s total (4x parallel)
git poly fetch
```

## Repository Discovery

`git-poly` automatically discovers repositories:

1. **Root repo** - The current directory (if it has `.git`)
2. **Git submodules** - Parsed from `.gitmodules`
3. **Fallback paths** - `database`, `apps/frontend`, `apps/backend`

## Why Atomic Commit-Push?

The `acp` command ensures consistency:

1. **Phase 1**: Stage and commit in **ALL** repos
2. **Phase 2**: Push **ALL** repos only if all commits succeeded

This prevents partial pushes if one repo fails, keeping your polyrepo in a consistent state.

## Development

```bash
git clone https://github.com/yourname/git-poly.git
cd git-poly

# Build
cargo build --release

# Run locally
cargo run -- status

# Test
cargo test
```

## License

MIT License - see [LICENSE](LICENSE) for details.

---

**Made with ❤️ in Rust**
