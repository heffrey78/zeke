# Branch Protection Configuration

This document describes the required branch protection rules that should be configured on the GitHub repository.

## Main Branch Protection Rules

Configure the following protection rules for the `main` branch:

### Required Status Checks
- ✅ Require status checks to pass before merging
- ✅ Require branches to be up to date before merging
- **Required checks:**
  - `Check`
  - `Rustfmt` 
  - `Clippy`
  - `Test Suite (stable)`
  - `Test Suite (beta)`
  - `Coverage`
  - `Integration Tests`
  - `Security Audit`
  - `Cross Platform (ubuntu-latest)`
  - `Cross Platform (macos-latest)` 
  - `Cross Platform (windows-latest)`
  - `CI Success`

### Pull Request Requirements
- ✅ Require a pull request before merging
- ✅ Require approvals: **1 approval** minimum
- ✅ Dismiss stale PR approvals when new commits are pushed
- ✅ Require review from code owners (if CODEOWNERS file exists)

### Additional Restrictions
- ✅ Restrict pushes that create files to the `main` branch (force PRs)
- ✅ Do not allow bypassing the above settings
- ✅ Apply rules to administrators

### Suggested Settings
- ✅ Allow force pushes: **Disabled**
- ✅ Allow deletions: **Disabled**

## Development Branch Protection (Optional)

For `develop` branch (if used):
- Same rules as main but with 0 required approvals for faster development iteration
- Required status checks still apply

## Configuration Steps

1. Go to repository Settings → Branches
2. Click "Add rule" 
3. Set branch name pattern: `main`
4. Enable all the checkboxes listed above
5. Add required status check names exactly as they appear in CI workflow
6. Save the protection rule

## Notes

- These rules ensure code quality and prevent broken code from reaching main
- All CI jobs must pass before merge is allowed
- Manual approval process ensures code review
- Rules apply to all contributors including maintainers