# SUN V2 — Licensing Transition and Compatibility
**Status:** SUN-CNR 1.0 ACTIVE prospectively from 2026-12-15 for SUN V2 Covered Materials. Since 2026-12-22, the operative V2 license is the root `LICENSE`; the historical V1 MIT license is preserved at `legacy/v1/LICENSE`.

## Current repository facts

- Repository visibility: public.
- GitHub plan and billing: unchanged.
- Current root `LICENSE`: SUN-CNR 1.0 for SUN V2.
- `legacy/v1/LICENSE`: preserved MIT license for historical V1 materials.
- Root `Cargo.toml`: `[workspace.package].license-file = "LICENSE"`; member packages inherit this file.
- Workspace crate manifests inherit the workspace `license-file` metadata.
- Root MIT notices and historical Git commits must be preserved during the
  transition.
- Activation changes the SUN V2 license file and Cargo license metadata only; it does not change source code, runtime or dependencies.

## Adopted license

SUN-CNR 1.0 is operative prospectively for SUN V2 Covered Materials from
2026-12-15. Keep legacy V1 and third-party materials under their existing
licenses. This activation does not revoke or narrow MIT rights already granted
for earlier releases and copies.

SUN-CNR permits use, study, modification, forks and free
redistribution **only for Non-Commercial Use**. All Commercial Use is
prohibited without prior, express written authorization from the rights holder,
including use that is free of charge and does not involve selling or
redistributing a copy.

## Permission matrix

| Activity | SUN-CNR treatment |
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

The existing root MIT license and earlier SUN V2 Cargo metadata granted MIT
permissions for copies distributed under those terms. Changing the license
file cannot revoke those permissions.

Consequently:
- old MIT releases and copies remain commercially reusable under MIT;
- old commits remain visible and cloneable in public Git history;
- the new restriction can govern only future distributions for which the
  licensor has authority to grant SUN-CNR; and
- any V2 contribution not owned or controlled by the licensor requires
  permission before being relicensed.

## Ownership and scope

The Licensor named in the operative text is Leonardo da Silva Paiva. Covered Materials remain limited to original materials within the SUN V2 root workspace that are owned or controlled by the Licensor and expressly distributed under SUN-CNR. Contributions not authorized under the applicable contribution policy and all Third-Party Materials are excluded and retain their applicable rights and licenses. The owner confirms that third-party review under Brazilian law has been completed; this repository does not reproduce the underlying legal opinion.

## Dependency and packaging review

At each future integration/release, inventory direct and transitive packages,
native libraries, DLLs, fonts, icons, documentation, fixtures and bundled
assets. Record component/version, upstream source, license text, notice
requirements, redistribution conditions and compatibility with SUN-CNR.
SUN-CNR cannot replace or narrow third-party licenses.

## Activation record

- [x] Brazilian legal review confirmed by the owner as completed by third parties.
- [x] Licensor name and venue inserted in the operative text.
- [x] Existing MIT grants preserved; no retroactive relicensing.
- [x] Effective date set to 2026-12-15.
- [x] Operative `LICENSE` added at the repository root by the 2026-12-22 reorganization (historical path before that date: `SUN-V2/LICENSE`).
- [x] Cargo workspace metadata changed to inherited `license-file = "LICENSE"`.
- [x] README and contribution policy aligned with the active license.
- [x] Root MIT license and GitHub visibility/billing left unchanged.

Third-party inventory and contributor-rights checks remain release-scoped obligations. Only materials owned or controlled by the Licensor and expressly distributed under SUN-CNR are Covered Materials.


## Activation record

- **Licensor:** Leonardo da Silva Paiva.
- **Venue:** Comarca de Volta Redonda, Estado do Rio de Janeiro, Brasil.
- **Effective date:** 2026-12-15.
- **Operative license:** [LICENSE](../../LICENSE).
- **Legal review:** the owner confirms third-party review under Brazilian law; the opinion itself is not included in the repository.

The operative license applies prospectively only to Covered Materials. It does not withdraw earlier MIT permissions or alter third-party licenses. The root `LICENSE` remains MIT for legacy and other materials outside the V2 license scope.
