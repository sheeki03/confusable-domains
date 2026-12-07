# Authorship

## The baseline

The six files under `baseline/tirith-v0.5.0/` were audited with `git log` and
`git blame` in the tirith repository at tag `v0.5.0`
(`474eb36e848db48df42dd3522900ebf1dfb938b3`).

- **One human author.** Every line of the four whole files, and every line in
  the two excerpted ranges, is attributed to the tirith maintainer
  (GitHub: [sheeki03](https://github.com/sheeki03)), who also maintains this
  repository. No other person has authored or committed to them.
- **History.** 18 commits touch the four whole files, from 2026-02-02 to
  2026-10-18.
- **AI assistance in the baseline.** 4 of those 18 commits carry a
  `Co-Authored-By` trailer naming an AI coding assistant:
  `4cc5f018`, `002097cb`, `725377f3`, `ede5264c`.
- **Third-party material.** The baseline's `confusables.txt` is a subset
  derived from Unicode data; see `NOTICE`. The baseline contains no other
  third-party code.

To reproduce the audit in a tirith checkout:

```sh
git log v0.5.0 --format='%h %ad %an | %(trailers:key=Co-authored-by,valueonly)' --date=short -- \
  crates/tirith-core/src/homoglyph.rs \
  crates/tirith-core/src/confusables.rs \
  crates/tirith-core/src/rules/hostname.rs \
  crates/tirith-core/assets/data/confusables.txt

git blame --line-porcelain v0.5.0 -- crates/tirith-core/src/rules/hostname.rs \
  | grep '^author ' | sort | uniq -c

git blame -L 77,150 --line-porcelain v0.5.0 -- crates/tirith-core/build.rs \
  | grep '^author ' | sort | uniq -c
git blame -L 677,735 --line-porcelain v0.5.0 -- crates/tirith-core/src/util.rs \
  | grep '^author ' | sort | uniq -c
```

## Licence

The baseline is AGPL-3.0-only in tirith and stays AGPL-3.0-only here. Nothing
was relicensed.

## Work after the baseline

- AI coding assistants are used in this repository. The maintainer reviews
  every change before it is merged and is responsible for it.
- Dataset contents are derived mechanically from published Unicode files by
  the pipeline in this repository. No dataset entry is written by an AI
  model.
- Code ported or adapted from another project keeps that project's licence
  notice and is listed in `NOTICE`.
