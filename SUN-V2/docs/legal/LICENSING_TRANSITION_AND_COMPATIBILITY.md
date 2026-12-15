# SUN V2 — Licensing Transition and Compatibility
**Status:** Proposal only; no operative license change in this PR.

## Current repository facts

- Repository visibility: public.
- GitHub plan and billing: unchanged.
- Root `LICENSE`: MIT.
- `SUN-V2/Cargo.toml`: `[workspace.package].license = "MIT"`.
- Workspace crate manifests inherit the workspace license.
- Root MIT notices and historical Git commits must be preserved during the
  transition.
- This proposal does not change source code, runtime, dependencies or package
  metadata.

## Proposed target

Adopt SUN-CNR 1.0 for future SUN V2 distributions only after rights clearance
and legal approval. Keep legacy V1 and third-party materials under their
existing licenses. Do not claim that a repository-wide license change can
retroactively revoke MIT rights already granted.

SUN-CNR is intended to permit use, study, modification, forks and free
redistribution **only for Non-Commercial Use**. All Commercial Use is
prohibited without prior, express written authorization from the rights holder,
including use that is free of charge and does not involve selling or
redistributing a copy.

## Permission matrix

| Activity | Proposed SUN-CNR treatment |
|---|---|
| Free download and viewing of source | Allowed |
| Personal use and independent study | Allowed |
| Education, classroom instruction and academic research | Allowed when genuinely educational/scholarly and not commercial exploitation |
| Theses, dissertations and scientific publications | Allowed when not used to support a commercial product/service or business operation |
| Modification and derivative works | Allowed for Non-Commercial Use |
| Forks | Allowed for Non-Commercial Use |
| Free redistribution of source/binaries | Allowed solely for Non-Commercial Use and under SUN-CNR |
| Sale, rental or paid licensing of copies | Prohibited |
| Commercial use by a company, even free of charge | Prohibited |
| Internal use in business operations | Prohibited |
| Use in commercial product or service development/delivery | Prohibited |
| Commercial hosting, SaaS, managed operation or infrastructure | Prohibited |
| Consulting, integration, installation, maintenance or support in commercial/professional activity | Prohibited |
| Commercial exception | Only by prior, express written authorization from the rights holder |
| Use of SUN branding to imply official endorsement | Not granted |

## Meaning of Commercial Use

Commercial Use includes direct or indirect use of Covered Materials in a
business, professional, revenue-generating or economically advantageous
activity. It includes use by or for a company, business, sole proprietorship,
professional practice or other organization in internal operations, product
development, service delivery, research and development, customer offerings,
hosting, integration or support.

The restriction applies whether the software is free, no Copy is transferred,
and no separate fee is charged for the act of using it. A company cannot avoid
the restriction by describing the use as internal evaluation or by having an
employee, contractor or service provider operate the software on its behalf.

Genuine teaching, academic/scientific research, theses, dissertations and
scholarly publication remain non-commercial when they are not a commercial
exploitation of SUN. The legal form of an educational or research institution
does not, by itself, convert bona fide academic activity into Commercial Use.

## GitHub Free safeguards

This proposal does not:
- change repository visibility;
- require a private repository;
- add paid GitHub products or services;
- alter billing, Actions settings, Packages settings or account plans; or
- remove public forks, issues, pull requests or collaboration features.

The license must permit GitHub's platform operations and user forks required
by the GitHub Terms of Service. It must not purport to prevent GitHub from
hosting, displaying, archiving, indexing or operating the public repository.

## Existing MIT grants: non-retroactivity

The existing root MIT license and SUN V2 Cargo metadata have already granted
MIT permissions for copies distributed under those terms. Changing the license
file cannot revoke those permissions.

Consequently:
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
assets. Record component/version, upstream source, license text, notice
requirements, redistribution conditions and compatibility with SUN-CNR.
SUN-CNR cannot replace or narrow third-party licenses.

## Activation checklist

- [ ] Brazilian legal review completed.
- [ ] Ownership/control of covered V2 materials confirmed.
- [ ] Contributor permissions resolved.
- [ ] Existing MIT grants explicitly grandfathered.
- [ ] Third-party inventory completed for the release being licensed.
- [ ] Final SUN-CNR text approved by the owner after legal review.
- [ ] Effective date and covered release identified.
- [ ] Separate activation PR reviewed and merged.
- [ ] Cargo metadata and packaging/license notices validated.
- [ ] README and release notes accurately identify the operative license.
- [ ] No GitHub billing or plan changes introduced.

Until every required item is complete, the existing MIT notices and metadata
remain unchanged and this proposal must not be represented as effective.
