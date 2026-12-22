# R4-012 — canonicalização de racionais no snapshot W09

**Estado:** FINDING CANDIDATO — P2 / ABERTO PARA REVISÃO
**Base:** `main` em `24154793dbc940c6be0c47b696f422e51e11e896`
**Escopo:** protótipo descartável R3, `r3_candidate_snapshots.py`
**Norma R1/R2:** não alteradas
**Produção CHRONOS/V2:** não autorizada

> Esta nota registra uma inconsistência de representação no decoder W09. Não é uma alegação de falha de integridade SHA-256, de equivalência de máquina ou de comportamento físico.

## 1. Finding

O encoder `_encode_value()` serializa `Fraction` como `{"$fraction":[numerator, denominator]}`. Como `Fraction` já é normalizada pelo Python, `capture()` produz pares reduzidos.

O decoder `_decode_value()` valida que o par seja uma lista de dois inteiros e que o denominador seja positivo, mas constrói `Fraction(pair[0], pair[1])` sem exigir `gcd(abs(numerator), denominator) == 1`. O teste agora cobre os dois candidatos serializados pelo W09 (P-D e P-E), além dos dois pontos de entrada (`restore()` e `replay_from_snapshot()`).

O método `_decode_artifact()` é compartilhado por `restore()` e `replay_from_snapshot()`. Portanto, a mesma representação alternativa é aceita nos dois pontos de entrada. O teste discriminante cobre ambos.

O método `_decode_artifact()` verifica:
1. digest SHA-256;
2. forma JSON e serialização JSON canônica (ordem de chaves/separadores);
3. consistência entre metadados externos e envelope;
4. tipos registrados e invariantes semânticas do estado.

Entretanto, depois de decodificar os valores tipados, não reserializa o estado e compara os bytes resultantes com o payload original. Assim, um payload JSON canônico contendo um par racional não reduzido — por exemplo, `[2, 4]` em vez de `[1, 2]` — passa pela verificação de checksum e é decodificado para o mesmo `Fraction(1, 2)`.

## 2. Classificação

- **FACT — implementação:** `_decode_value()` aceita pares inteiros com denominador positivo e delega a normalização ao construtor `Fraction`.
- **FACT — implementação:** `_decode_artifact()` valida a canonicalização JSON, mas não compara o payload com a reserialização canônica do estado tipado.
- **OBSERVATION — reprodução:** o teste `test_r4_012_canonical_snapshot_encoding.py` altera um par `Fraction` para um par equivalente não reduzido, recalcula o SHA-256 e observa que `restore()` retorna `OK` com estado igual ao original, embora os bytes não sejam os que `_canonical_payload()` produziria para esse estado.
- **LIMITAÇÃO:** SHA-256 aqui detecta corrupção acidental; não autentica o autor do artefato. O finding não deve ser descrito como bypass de autenticação.
- **INFERENCE:** se o formato promete uma única representação canônica por estado, aceitar múltiplas representações tipadas equivalentes viola essa propriedade de canonicalização e permite artefatos semanticamente iguais com digests diferentes.
- **UNKNOWN:** R1 não prescreve o formato binário/JSON de snapshot candidato-local; portanto, não classificar isto como violação normativa de hardware ou de R1.

## 3. Impacto

A captura normal continua determinística: `capture()` sempre usa objetos `Fraction` normalizados e o encoder emite pares reduzidos. O problema aparece na aceitação pelo `restore()`: o decoder aceita representações que o próprio encoder nunca emitiria.

Isso enfraquece a garantia local de canonicalização do artefato, mas não muda o estado restaurado nem demonstra divergência temporal. Severidade proposta: **P2**, limitada ao formato candidate-local W09.

## 4. Recomendação de correção — ainda não implementada

Uma correção candidate-local deve rejeitar pares racionais não reduzidos no decoder, ou validar após a decodificação que a reserialização canônica do estado reproduz byte a byte o payload original. A segunda abordagem também verifica a canonicalização de todos os tipos compostos.

A correção deve preservar:
- denominador estritamente positivo;
- tipos inteiros exatos (sem aceitar bool como int);
- JSON canônico;
- validação semântica integral antes de expor o estado restaurado;
- atomicidade do restore.

Não modificar R1, R2 ou o contrato normativo durante R4. Qualquer alteração do protótipo deve ficar isolada em branch/PR própria e ser submetida a testes Linux/Windows.

## 5. Caso discriminante

1. Capturar um estado P-D válido com pelo menos um campo `Fraction`.
2. Decodificar o envelope JSON.
3. Substituir um par `[n, d]` por `[2n, 2d]`, preservando o valor racional.
4. Serializar novamente com as mesmas regras JSON canônicas.
5. Recalcular o SHA-256.
6. Executar `restore()`.

**Resultado observado no código atual:** para P-D e P-E, `restore()` e `replay_from_snapshot()` aceitam o artefato; ambos produzem o estado semanticamente igual ao original. A reserialização pelo encoder produz bytes diferentes do payload aceito.

## 6. Disposição

- R4-012: **P2 / OPEN — candidato a finding**, sujeito a revisão independente.
- R1/R2: inalterados.
- Protótipo: sem alteração nesta PR.
- R5: permanece BLOCKED.
- Nenhum candidato P-A/P-D/P-E selecionado.
- Nenhum código de produção CHRONOS/V2 criado ou autorizado.

---

## 7. Correção candidate-local — 2026-11-30

A implementação R3 candidate-local foi atualizada para que _decode_value() rejeite pares racionais cujo par numerador/denominador não corresponda à forma reduzida produzida por Fraction. A validação mantém:
- denominador estritamente positivo;
- tipos inteiros exatos (bool não é aceito como int);
- representação reduzida e única;
- rejeição compartilhada por restore() e replay_from_snapshot().

Testes dirigidos:
- P-D: payload racional não reduzido com JSON canônico e SHA-256 recalculado deve produzir IncompatibleSnapshot; estado ativo permanece idêntico e nenhum estado restaurado é publicado.
- P-E: mesmo discriminante, também em restore() e replay_from_snapshot().
- Replay rejeitado não chama o callback de aplicação e não avança o cursor.
- Snapshot semanticamente inválido por excesso no ledger de duração, mas com JSON canônico e digest correto, deve ser rejeitado pelo restore com preservação do objeto ativo e restored_state=None.

Branch: fix/r4-012-canonical-w09-snapshots-20261130

Validação: pendente de CI no HEAD final. Nenhum resultado PASS é declarado nesta etapa.

Limites: alteração somente no protótipo descartável R3 e testes. R1/R2 permanecem inalterados; nenhum código de produção CHRONOS/V2 foi alterado. O finding permanece OPEN até CI, revisão independente e aceitação formal.


## 8. Disposição do limite de escopo — 2026-11-30

A decisão de escopo está registrada em `R4_012_SCOPE_DISPOSITION_2026-11-30.md`: para R4, P-D/P-E são aceitos somente como snapshots candidate-local. Isso não satisfaz nem substitui R1 §7.4, §11, §16.10 ou C11 para snapshot integral da máquina SMS. A validação end-to-end da máquina permanece requisito explícito de integração posterior a R5. A correção de canonicalização e o teste de restore semântico foram incorporados ao candidato consolidado; sua CI deve ser executada no SHA consolidado. R4-012 continua sujeito à revisão independente.


---

## 5. Disposição R4 vigente — reconciliação histórica (12/12/2026)

A disposição vigente está em `R4_INITIAL_FINDINGS_20261212.md`, seção 8: **R4-012 CLOSED WITH ACCEPTED LIMITATIONS para snapshot/restore candidate-local**. O status P2/OPEN nas seções históricas deste documento descreve o estado anterior à revisão de R4.

Limites que continuam obrigatórios:
- A canonicalização e a rejeição semântica atômica foram validadas apenas para o modelo descartável P-D/P-E.
- SHA-256 fornece integridade do payload, não autenticação.
- O snapshot não inclui CPU/Z80, barramento, IRQ/NMI, VDP, PSG/YM2413 ou estado integral da máquina SMS.
- R1 C11 e a integração de máquina permanecem requisitos de R5; esta disposição não aprova R4 nem autoriza produção CHRONOS/V2.

A evidência de validação está registrada em `R4_INITIAL_FINDINGS_20261212.md` e CI #48930902013. N02 permanece OPEN/HIGH; R4 BLOCKED/NOT APPROVED; R5 BLOCKED.
