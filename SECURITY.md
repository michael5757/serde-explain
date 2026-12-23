# Reporting a security issue

Please use [GitHub's private reporting form](https://github.com/michael5757/serde-explain/security/advisories/new)
for a suspected security problem. Include the crate version or commit, a
small example with invented data, the behavior you observed and its impact.

Keep private payloads, credentials and production logs out of reports.
The text returned by `Diagnostic::detail()` may quote input values.
JSON pointers can also include sensitive object keys.

For ordinary parsing bugs, use the public issue tracker with a minimal,
sanitized example.
