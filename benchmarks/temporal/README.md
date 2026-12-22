# SUN V2 temporal benchmarks

This package is a disposable benchmark/prototype target. It is not a production
scheduler and it does not select a deadline data structure.

## What is measured

- Exact clock-domain operations: advance, preview, future rational edge,
  snapshot/restore, and rational-instant comparison.
- Nominal ratio candidates 1/1, 2/1, 3/1, 3/2, and the PAL service-reference
  VDP/CPU ratio 10,640,684 / 3,546,893. The PAL ratio is a source-derived
  candidate for arithmetic coverage, not a claim about every PAL board.
- A/B arithmetic candidates using u64 and u128 common-time/cycle fields, with the same checked conversion and rational-edge algorithms; widths are compared for 1/1, 2/1, 3/1, 3/2 and the PAL service-reference ratio.
- Width-candidate snapshot and rational-instant layout sizes, plus a u64 3/1 boundary check showing overflow on the first tick beyond its representable horizon.

- A test-only capacity model (`src/capacity_model.rs`) injects deterministic reservation failures into sorted-vector and heap+index candidates, checking logical atomicity for schedule/replacement, dispatch output, snapshot output and heap compaction. It never induces real OOM; the std BTreeMap path is documented as lacking stable fallible node reservation and is not modeled as recoverable.
- Rational-deadline agenda candidates now store `RationalInstant` directly as the ordering key (no integer quantization): sorted vector, binary heap with lazy generation removal, and indexed BTreeMap.
- Rational agenda workloads cover sparse, dense ties, simultaneous bursts, generation replacement, snapshots and coordinates near the u128 limit. Scenarios include NTSC nominal 3:1 and 3:2 ratios plus the PAL service-reference candidate with maximum legal arithmetic phase; these are mathematical fixtures, not claims about physical reset phase.
- All three rational agendas are cross-checked by deterministic trace digest before timing. Equal rational instants are grouped into simultaneous batches; stable owner/id/generation ordering is canonical output only, not physical precedence.
- Rational agenda timing reports p50/p95/p99, allocations and estimated storage. The current harness does not yet model bounded capacity, fallible allocation/OOM, cancellation compaction budgets or production snapshots; no agenda is selected.

- Three agenda candidates with identical owner/identity/generation semantics:
  sorted vector, binary heap with lazy stale-generation removal, and BTreeMap
  with an identity index.
- Sparse, dense/tied, simultaneous-burst, replacement-heavy, snapshot-heavy,
  and near-u128-limit event workloads.

The width comparison is a minimal arithmetic candidate, not a full copy of `ClockDomain` or its complete production snapshot contract. It applies the same checked quotient/remainder algorithm using native u64 or u128 arithmetic for the selected width; rational fractional comparison retains u128 cross-products because each fraction component is u64. The benchmark compares arithmetic, checked representability, rational ordering and candidate layout. It does not benchmark a new production implementation or select a width. The width-candidate `snapshot_restore` case measures only copying/restoring this minimal candidate state; it does not include production `ClockDomain::restore` validation and must not be read as full snapshot-restore latency.

Same-time events are returned as a single bucket. Canonical identity ordering
inside a bucket exists only for deterministic comparison; it is not physical
precedence. The benchmark does not emulate SMS clocks or infer hardware phases.

### Repetição em hardware Windows local

Para obter uma medição representativa fora do runner hospedado, execute no PowerShell a partir da raiz do repositório:

```powershell
.\SUN-V2\benchmarks\temporal\run_windows_benchmark.ps1
```

O script executa três processos Release independentes, cada um com 3 warmups e 101 amostras, registra CPU/RAM/Windows/toolchain/commit/plano de energia ativo e gera um ZIP em `%TEMP%`. Não altera plano de energia, prioridade ou afinidade e não coleta traces por instrução/evento; apenas CSVs agregados. Pode-se informar `-OutputDirectory` para escolher outro destino.

## Metrics and limitations

The executable reports p50/p95/p99 nanoseconds per operation, operation count per
sample, allocation count/bytes per run and peak live bytes measured by a
benchmark-only global allocator, plus an estimated container-storage high-water
mark. Each case performs three unmeasured warm-up runs and verifies that
measured samples retain the same result digest. The p99 value is a nearest-rank
estimate from 101 samples and is indicative, not a high-confidence tail bound.
The BTreeMap storage estimate is approximate because the standard library does not expose
node capacities. Workloads and PRNG seeds are fixed. The CI workflow executes three independent
process runs per platform; each process takes 101 samples per case. Compare the
median of run-level percentiles and retain the range, not only a single run.

Results are host- and toolchain-specific. Compare Linux and Windows runs only
with the same commit, pinned Rust toolchain, workload parameters, and runner
class. Microbenchmarks do not establish 60 FPS, frame pacing, input-to-photon,
or emulator compatibility. No representation or agenda choice is frozen by
these results.

Run from the repository root:

```powershell
cargo run --manifest-path SUN-V2/Cargo.toml --release --locked -p sun-chronos-bench --bin temporal-bench
```
