# chocolate-next: an experimental Chocolate candidate on VODKA

**Experimental. Not for `main`.** This branch (`experimental/vodka-next`) must never be merged
into Chocolate `main` without the runtime benchmarks in the promotion rule below. Nothing on it
has been run on hardware; nothing here claims it performs better than Chocolate.

## Provenance

| | |
|---|---|
| Base tree | VODKA (skuza-oss/vodka) tag `v0.5.5`, commit `8c65543e1b02bdb7c3c84e28a6f285f5685c7121` |
| Compared with | Chocolate (foldedapples/chocolate) `main` at `cc25d39152e448c56a2a91650430b24a85b84cf0` |
| History | VODKA's own history up to `8c65543`, authors unchanged; Chocolate's changes are separate commits on top |
| Licence | GPL-3.0-or-later (both trees); VODKA's `LICENSE` and the notices under `third-party/` and `crates/larp-gpu/d3d12ma/` are kept as they are |

When the branch was made, `v0.5.5` was VODKA's newest tag and `main` of VODKA was at the same commit.

## Purpose

`docs/perf/vodka-candidate.md` on Chocolate `main` plans a Chocolate build on VODKA's crates. This
branch is its first step: VODKA's tree as it is, with Chocolate's identity added in small commits,
so that it can be built and run side by side with Chocolate and VODKA and benchmarked. It is
named `chocolate-next` and keeps its own data and cache folders, so it never shares saves or
caches with either.
