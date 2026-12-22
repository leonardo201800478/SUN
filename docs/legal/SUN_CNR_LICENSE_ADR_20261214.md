# SUN V2 — Licensing Decision Record: SUN-CNR 1.0
**Date:** 2026-12-14
**Status:** APPROVED AND ACTIVATED — 2026-12-15; owner confirms independent review under Brazilian law
**Scope:** SUN V2 only; no change to legacy V1 or third-party materials

## 1. Context

The repository currently contains a root `LICENSE` granting the MIT License.
The SUN V2 workspace also declares `license = "MIT"` in
`SUN-V2/Cargo.toml`, inherited by its workspace packages.

The project owner has confirmed the intended policy: SUN V2 may be downloaded,
used, studied, modified, forked and redistributed free of charge for
non-commercial purposes. **All Commercial Use is prohibited without prior,
express written authorization from the rights holder, even when the software
is obtained and used free of charge and no copy is sold or redistributed.**

The restriction is intended to cover commercial organizations' internal
operations as well as commercial products, services, hosting, SaaS,
infrastructure, integrations and professional services. Genuine personal,
educational, academic, scientific and nonprofit community uses remain
permitted when they are not undertaken to support a commercial product,
service or business operation.

The architecture charter requires an explicit owner-approved legal ADR for
licensing changes. The owner's instruction in the 2026-12-14 project
conversation confirms this policy direction and authorizes preparation of the
revised candidate. It is not proof of copyright ownership or a substitute for
qualified legal review.

## 2. Decision proposed

Prepare **SUN Community Non-Commercial Rights License (SUN-CNR) 1.0**, a
source-available license that grants use, modification, forking and free
redistribution only for Non-Commercial Use, while reserving all Commercial Use
to the rights holder.

The proposed license:

- permits free download, access, study, execution and compilation for
  Non-Commercial Use;
- permits modification, derivative works and forks for Non-Commercial Use;
- permits free redistribution of unmodified or modified copies solely for
  Non-Commercial Use, subject to notices and this License;
- prohibits Commercial Use whether or not the software is free of charge,
  whether or not a copy is transferred, and whether or not the use itself
  generates a separate fee;
- prohibits internal business use, commercial product/service development,
  commercial hosting, SaaS, infrastructure, integration and professional
  services involving the Covered Materials;
- reserves commercial exceptions to a separate, prior, express written
  authorization from the rights holder;
- preserves genuine personal, educational, academic, scientific and nonprofit
  community uses that are not commercial exploitation;
- preserves third-party rights and licenses; and
- is not an OSI-approved Open Source license.

The full candidate text is in
[`LICENSE-SUN-CNR-1.0-DRAFT.md`](../../LICENSE-SUN-CNR-1.0-DRAFT.md).

## 3. GitHub Free compatibility

The repository remains public. The proposal does not require a paid GitHub
plan, a private repository, paid Actions, paid Packages or repository
administration features.

The license permits GitHub viewing, forks, clones and collaboration features
to the extent required by GitHub's Terms of Service. It does not attempt to
prevent GitHub from exercising the rights granted to it to host, display,
archive, index and operate a public repository.

## 4. Critical transition constraints (pre-activation record)

### 4.1 Existing MIT grants

The current repository root license and SUN V2 Cargo metadata both declare MIT.
The MIT grant already made for previously distributed copies cannot be
retroactively withdrawn by replacing a file or changing metadata.

Consequently:

- this proposal does not replace the root `LICENSE`;
- this proposal does not change `SUN-V2/Cargo.toml` or package metadata;
- previously distributed versions and copies remain subject to the MIT grant
  they received;
- the proposed restriction can apply prospectively only to a release for which
  the rights holder has authority to grant SUN-CNR; and
- a public Git history will continue to expose prior commits and their prior
  license terms.

The owner must understand that prior MIT-licensed copies remain commercially
reusable under the rights already granted. This proposal does not claim to
withdraw or narrow those rights.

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
SUN licensor. It cannot override third-party licenses. The actual release
contents, fixtures, tests, assets and dependency graph must be inventoried
before activation.

The current Cargo lockfile is not, by itself, a complete inventory of all
repository materials or future host dependencies. Exact versions, notices,
license texts and redistribution obligations must be reviewed when those
components are introduced or distributed.

## 5. Consequences

### Positive
- Preserves free access, study, modification, forks and redistribution for
  non-commercial community use.
- Establishes that free-of-charge use by a business in its commercial
  operations is still prohibited.
- Reserves commercial exploitation and exceptions to the rights holder.
- Preserves genuine academic, educational, scientific and personal use.
- Does not require changing GitHub plan or repository visibility.

### Negative and residual risks
- SUN-CNR is not an OSI-approved Open Source license.
- Existing MIT releases and copies remain commercially reusable under their
  existing grants.
- A public repository remains viewable and forkable under GitHub's Terms.
- Ownership, enforceability and interpretation require qualified legal review.
- The license does not prevent independent reimplementation or control ideas,
  methods and concepts that copyright law does not protect.
- The license cannot restrict third-party components beyond their own terms.

## 6. Activation gate (historical; superseded by the activation addendum)

The following list records the pre-activation gate. Its historical status is superseded by the activation addendum in Section 9; release-scoped ownership, contributor and third-party checks remain applicable:

1. Qualified legal review of the complete license under Brazilian law and
   relevant distribution jurisdictions.
2. Written confirmation of ownership/control of all covered V2 materials,
   including employment/contract review where applicable.
3. Contributor-rights review and permissions for any material not solely
   controlled by the licensor.
4. Third-party inventory and compatibility review for all distributed
   components and assets.
5. Owner's explicit approval of the final reviewed text and effective date.
6. A separate activation PR that:
   - adds the operative `SUN-V2/LICENSE`;
   - updates the SUN V2 README and contribution policy;
   - updates Cargo metadata to a documented custom license identifier or
     `license-file` strategy supported by Cargo;
   - preserves the root MIT license for legacy V1 and any other materials
     still governed by it;
   - adds third-party notices and an auditable inventory; and
   - validates packaging, metadata and repository license presentation.

No release, package or file is to be represented as SUN-CNR-licensed before
this gate passes.

## 7. Legal references

- Brazil, Law 9.609/1998:
  https://www.planalto.gov.br/ccivil_03/leis/l9609.htm
- Brazil, Law 9.610/1998:
  https://www.planalto.gov.br/ccivil_03/leis/l9610.htm

## 8. Historical approval record

**Owner policy confirmation:** On 2026-12-14, the owner expressly confirmed
that SUN V2 must not be used commercially even when obtained and used free of
charge. The owner also confirmed that commercial exceptions require express
authorization from the rights holder.

**Interpretation:** This confirms the intended policy for the candidate text.
It does not make this draft operative, establish copyright ownership, waive
existing MIT grants, or replace qualified legal review.

**Result as of 2026-12-14:** NON-COMMERCIAL-USE POLICY RECORDED; DRAFT REVISED; LICENSE NOT YET ACTIVATED. Superseded by the 2026-12-15 activation addendum below.


## 9. Activation addendum — 2026-12-15

The owner confirmed that the complete SUN-CNR 1.0 text was reviewed by third parties against applicable Brazilian legal requirements and expressly approved its activation. This record reflects the owner's confirmation; the underlying third-party legal opinion is not reproduced in this repository.

- **Licensor named in the operative text:** Leonardo da Silva Paiva.
- **Selected venue:** Comarca de Volta Redonda, Estado do Rio de Janeiro, Brasil.
- **Effective date:** 2026-12-15.
- **Operative text:** [SUN-V2/LICENSE](../../LICENSE).
- **Cargo metadata:** V2 workspace packages inherit `license-file = "LICENSE"` from the workspace root, as supported by Cargo workspace package inheritance.
- **Historical draft:** [LICENSE-SUN-CNR-1.0-DRAFT.md](../../LICENSE-SUN-CNR-1.0-DRAFT.md).

This activation is prospective. The root `LICENSE` remains MIT. Copies and releases distributed under MIT before the effective date retain the rights already granted; no prior MIT grant is revoked or narrowed. Third-party materials remain governed by their own licenses and are excluded from Covered Materials. SUN-CNR applies only to materials owned or controlled by the Licensor and expressly distributed under it.
