# SUN V2 — Licensing Decision Record: SUN-CNR 1.0
**Date:** 2026-12-14  
**Status:** PROPOSED — OWNER AUTHORIZATION TO PREPARE DRAFT; LEGAL REVIEW AND RIGHTS CLEARANCE REQUIRED  
**Scope:** SUN V2 only; no change to legacy V1 or third-party materials

## 1. Context

The repository currently contains a root `LICENSE` granting the MIT License.
The SUN V2 workspace also declares `license = "MIT"` in
`SUN-V2/Cargo.toml`, inherited by its workspace packages.

The project owner has requested a model that keeps SUN V2 source code publicly
available and free to obtain, use, study, modify, compile, fork and redistribute,
while preventing third parties from selling copies or charging for a copy
license. Paid hosting, managed operation, SaaS access, infrastructure,
installation, consulting, integration, customization, maintenance and support
are intended to remain permitted.

The architecture charter at
`docs/architecture/sun-v2-architecture-charter.md` requires an explicit
owner-approved legal ADR for any licensing change. The owner's instruction in
the 2026-12-14 project conversation authorizes preparation of this proposal.
It is not a substitute for legal review or proof of ownership.

## 2. Decision proposed

Prepare **SUN Community Non-Resale License (SUN-CNR) 1.0**, a source-available
license with a restriction on Commercial Resale of Copies.

The proposed license:

- allows free download, access, use, study, modification, compilation, forks
  and redistribution;
- requires redistributed Copies to remain free of charge and carry the
  license and notices;
- prohibits sale, rental, paid licensing, paid downloads and paywalls for
  Copies or their source;
- explicitly permits paid Hosted Services, SaaS, infrastructure, installation,
  consulting, integration, customization, maintenance and support;
- preserves the rights and licenses of third-party components;
- does not grant SUN trademarks or branding rights; and
- is not an OSI-approved Open Source license.

The full candidate text is in
[`LICENSE-SUN-CNR-1.0-DRAFT.md`](../../LICENSE-SUN-CNR-1.0-DRAFT.md).

## 3. GitHub Free compatibility

The repository remains public and the proposal does not require a paid GitHub
plan, a private repository, paid Actions, paid Packages, or repository
administration features.

GitHub's current pricing documentation lists unlimited public repositories
under Free and lists Draft pull requests as available for public repositories.
The proposed PR therefore uses the existing public-repository workflow; no
billing or plan setting is changed.

The license expressly permits GitHub viewing, forks, clones and collaboration
features to the extent required by GitHub's Terms of Service. It does not attempt
to prevent GitHub from exercising the rights granted to it to host, display,
archive, index and operate a public repository.

## 4. Critical transition constraints

### 4.1 Existing MIT grants

The current repository root license and SUN V2 Cargo metadata both declare MIT.
The MIT grant already made for previously distributed copies cannot be
retroactively withdrawn by replacing a file or changing metadata.

Consequently:

- this PR does not replace the root `LICENSE`;
- this PR does not change `SUN-V2/Cargo.toml` or package metadata;
- previously distributed versions and copies remain subject to the MIT grant
  they received;
- the proposed restriction can apply prospectively only to a release for which
  the rights holder has authority to license all included material under
  SUN-CNR; and
- a public Git history will continue to expose prior commits and their prior
  license terms.

The owner must explicitly accept that prior MIT-licensed copies remain
commercially reusable under the rights already granted.

### 4.2 Ownership and contributor rights

Git commit authorship is not proof of copyright ownership. Before activation,
the project must establish that the person or entity granting SUN-CNR owns or
controls all rights in the covered V2 materials.

The review must consider:
- contributions by any other person, contractor or organization;
- employment, service, university or other contractual obligations;
- code generated or supplied under third-party terms;
- imported fixtures, tests, vectors, documentation and assets; and
- whether a separate contributor agreement or permission is required.

Brazilian Law 9.609/1998, particularly Article 4, may affect ownership of
software developed in an employment or service relationship. The applicable
facts and contracts must be reviewed by qualified counsel.

### 4.3 Third-party components

SUN-CNR applies only to original materials whose rights are controlled by the
SUN licensor. It cannot override third-party licenses.

The current SUN V2 Cargo workspace has only internal workspace packages in
its lockfile and no crates.io packages. This is only a statement about the
current lockfile, not a completed inventory of all repository fixtures or
future host dependencies.

Before integrating Slint, WGPU, CPAL, SDL3 or other external dependencies,
their exact resolved versions, transitive dependencies, license texts and
distribution obligations must be inventoried.

Slint's Royalty-free Desktop, Mobile and Web Applications License 2.0 permits
distribution of Slint as part of an application subject to its attribution
condition and restrictions. The SUN license must not claim to relicense Slint
or remove its notices. The exact Slint license accepted for the actual version
must be recorded at integration time.

## 5. Consequences

### Positive
- Preserves public source availability and free community use.
- Allows free forks and redistribution.
- Allows paid hosting and professional services.
- Establishes a clear prohibition on selling Copies.
- Does not require changing the GitHub plan or repository visibility.

### Negative and residual risks
- SUN-CNR is not an OSI-approved Open Source license.
- Existing MIT releases and copies remain commercially reusable under their
  existing grants.
- A public repository remains viewable and forkable under GitHub's Terms.
- Enforceability and interpretation of the resale/service boundary require
  legal review, especially across jurisdictions.
- The license does not prevent independent reimplementation or use of
  unprotected ideas and behavior.
- The license cannot restrict third-party components beyond their own terms.

## 6. Activation gate

SUN-CNR is **not active** until all of the following are complete:

1. Qualified legal review of the complete license under Brazilian law and
   relevant distribution jurisdictions.
2. Written confirmation of ownership/control of all covered V2 materials,
   including employment/contract review where applicable.
3. Contributor-rights review and permissions for any material not solely
   controlled by the licensor.
4. Third-party inventory and compatibility review for all distributed
   components and assets.
5. Owner's explicit final approval of the reviewed license text and effective
   date.
6. A separate activation PR that:
   - adds the operative `SUN-V2/LICENSE`;
   - updates the SUN V2 README and contribution policy;
   - updates Cargo metadata to a documented custom license identifier or
     `license-file` strategy supported by Cargo;
   - preserves the root MIT license for legacy V1 and any other materials
     still governed by it;
   - adds third-party notices and an auditable inventory; and
   - validates packaging, metadata and repository license presentation.

No release or file is to be represented as SUN-CNR-licensed before this gate
passes.

## 7. GitHub references

- GitHub Terms of Service, Section D.5 (public content and forking):
  https://docs.github.com/en/site-policy/github-terms/github-terms-of-service
- GitHub Terms of Service, Section D.6 (contributions under repository license):
  same document.
- GitHub Free plan and public repository features:
  https://github.com/pricing
- GitHub repository visibility and Free plan:
  https://docs.github.com/en/repositories/creating-and-managing-repositories/about-repositories

## 8. Legal references

- Brazil, Law 9.609/1998:
  https://www.planalto.gov.br/ccivil_03/leis/l9609.htm
- Slint Royalty-free License 2.0:
  https://www.slint.dev/legal/royalty-free/

## 9. Approval record

**Owner authorization:** The owner instructed on 2026-12-14 to proceed with
preparing and implementing the proposed licensing change, while preserving
GitHub Free compatibility.

**Interpretation of this approval:** authorization to prepare this candidate
and open a review PR only. It does not make this draft operative, establish
copyright ownership, waive existing MIT grants, or replace qualified legal
review.

**Current result:** PROPOSAL DOCUMENTED; LICENSE NOT ACTIVATED.
