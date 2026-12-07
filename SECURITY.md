# Security policy

## Reporting a vulnerability

Please report security problems privately, not in a public issue.

Use GitHub's private vulnerability reporting for this repository
("Security" tab, "Report a vulnerability"). You should get an acknowledgement
within five working days.

Please include what you found, how to reproduce it, and the version of the
crate and of the dataset you used.

## What counts

- An input that makes the library panic, hang or use unbounded memory.
- A dataset, signature or key that is accepted when it should be rejected.
- A name that the strict IDNA2008 mode accepts although the RFCs forbid it,
  or two confusable names whose skeletons differ because of a bug.

A name that is confusable but not flagged because Unicode's data does not list
the pair is a data limitation, not a vulnerability; an ordinary issue is fine.

## Supported versions

The project is in early development. Only the latest release is supported.
