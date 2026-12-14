# SUN V2 — Licensing Transition and Compatibility
**Status:** Proposal only; no operative license change in this PR.

## Current repository facts

- Repository visibility: public.
- GitHub default plan compatibility: no plan or billing changes are proposed.
- Root `LICENSE`: MIT.
- `SUN-V2/Cargo.toml`: `[workspace.package].license = "MIT"`.
- Workspace crate manifests inherit the workspace license.
- Current `SUN-V2/Cargo.lock` contains only internal workspace packages; it
  does not yet represent the planned Slint/WGPU/CPAL/SDL3 host stack.
- Root MIT notices and historical Git commits must be preserved during the
  transition. Some tests and legacy materials may depend on the existing root
  MIT notice.

## Proposed target

Adopt SUN-CNR 1.0 for future SUN V2 distributions only after rights clearance
and legal approval. Keep legacy V1 and third-party materials under their
existing licenses. Do not claim that a repository-wide license change can
retroactively revoke MIT rights already granted.

## Permission matrix

| Activity | Proposed SUN-CNR treatment |
|---|---|
| View, clone, download source | Allowed at no charge |
| Use and execute | Allowed |
| Study and modify | Allowed |
| Compile and test | Allowed |
| Public fork on GitHub | Allowed |
| Free redistribution of source/binaries | Allowed, under SUN-CNR |
| Sell source or binary copies | Prohibited |
| Charge for a copy/license/download | Prohibited |
| Paid Hosted Service / SaaS | Allowed |
| Paid hosting, compute, storage, bandwidth | Allowed |
| Paid installation, support, consulting, integration | Allowed |
| Voluntary donation not required for access | Allowed |
| Use SUN branding to imply official endorsement | Not granted |

## GitHub Free safeguards

This proposal does not:
- change repository visibility;
- require a private repository;
- add paid GitHub products or services;
- alter billing, Actions settings, Packages settings or account plans; or
- remove public forks, issues, pull requests or collaboration features.

GitHub's pricing page currently lists unlimited public repositories under
Free. Draft pull requests are listed as available for public repositories.
The PR for this proposal uses existing public-repository capabilities.

The license must permit GitHub's platform operations and user forks required
by the GitHub Terms of Service. It must not purport to prevent GitHub from
hosting, displaying, archiving, indexing or operating the public repository.

## Existing MIT grants: non-retroactivity

The existing root MIT license and SUN V2 Cargo metadata have already granted
MIT permissions for copies distributed under those terms. Changing the license
file cannot revoke those permissions.

The owner must accept that:
- old MIT releases and copies remain commercially reusable under MIT;
- old commits remain visible and cloneable in public Git history;
- the new restriction can govern only future distributions for which the
  licensor has authority to grant SUN-CNR; and
- any V2 contribution not owned or controlled by the licensor requires
  permission before being relicensed.

## Ownership review

Before activation, review the chain of title for every covered V2 component.
Commit authorship alone does not prove copyright ownership. Check all
contributors, contractors, employment/service agreements, institutional
policies and external materials. Article 4 of Brazilian Law 9.609/1998 can
allocate software rights to an employer or contracting party in specified
circumstances.

## Dependency and packaging review

At each future integration/release, inventory direct and transitive packages,
native libraries, DLLs, fonts, icons, documentation, fixtures and bundled
assets. Record:
- component and exact version;
- upstream URL and pinned source/release;
- license identifier and license text;
- copyright/notice requirements;
- redistribution conditions;
- static/dynamic linking or bundling context; and
- compatibility with SUN-CNR and the intended binary distribution.

Slint's Royalty-free License 2.0 allows Slint to be distributed as part of a
desktop/mobile/web application subject to attribution and other restrictions.
It does not transfer Slint's copyright or license the framework under SUN-CNR.
The exact license must be checked against the version actually resolved.

## Activation checklist

- [ ] Brazilian legal review completed.
- [ ] Ownership/control of covered V2 materials confirmed.
- [ ] Contributor permissions resolved.
- [ ] Existing MIT grants explicitly grandfathered.
- [ ] Third-party inventory completed for the release being licensed.
- [ ] Slint and native dependency terms verified for the exact resolved versions.
- [ ] Final SUN-CNR text approved by the owner.
- [ ] Effective date and covered release identified.
- [ ] Separate activation PR reviewed and merged.
- [ ] Cargo metadata and packaging/license notices validated.
- [ ] README and release notes accurately identify the license.
- [ ] No GitHub billing or plan changes introduced.

Until every required item is complete, the existing MIT notices and metadata
remain unchanged and this proposal must not be represented as effective.
