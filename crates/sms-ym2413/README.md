# `sun-sms-ym2413` — core digital YM2413 para SMS (V2)

Crate dedicado ao core digital YM2413 utilizado pelo SMS. Ele reúne os módulos existentes na V1 para barramento interno, EG/PG, operadores, LFOs, Rhythm, síntese e saídas digitais. O conteúdo foi portado do código autoral do responsável em `legacy/v1/source/native/ym2413`; o código legado continua fora do workspace ativo e não é dependência de build. A licença MIT preservada está em `LICENSE`.

## Limite do port

Este crate porta componentes do core; não é uma integração completa de produção do YM2413 no SMS. O scorecard histórico deixa pendentes a composição/dispatch final de nove canais, o PCM/DAC validado, as portas e perfil físicos e a ligação a PSG/host. Portar código ou passar testes de software não fecha essas lacunas, não demonstra gameplay e não promove candidatos históricos a FACT físico.

## Contrato temporal

O core avança apenas por uma contagem explícita de clocks de entrada fornecida pelo chamador. Não cria scheduler, não converte `MachineTime` em clocks YM2413, não escolhe razão/fase/epoch/reset entre YM2413 e SMS, não agenda escrita no barramento SMS e não usa CPAL, Slint, VSync nem tempo de parede. A relação entre clock YM2413 e CHRONOS continua UNKNOWN até existir perfil/evidência aceita. Uma integração futura deverá receber sua ordenação causal de CHRONOS; nenhuma API do crate libera I/O de produção.

A interface estrutural em `clock_input` transporta `Ym2413InputClockBlock` por `Ym2413InputClockSink`. Há receivers para o core isolado e para core+PG serial transacional; o recibo expõe apenas contagem local, rotações completas, slot e fase do YM2413. A interface não valida origem/autorização CHRONOS, nem cria conversão temporal ou ligação à `SmsMachine`.

As portas SMS `$F0–$F2`, autorização BUS-A07, `IoRead`/`IoWrite` de produção, presença física por revisão e roteamento PSG/FM estão fora do escopo. Saídas digitais MO/RO permanecem separadas de conversão DAC/PCM. Rede analógica, escala acústica, fidelidade física, compatibilidade de gameplay e snapshot/replay composto não são afirmados.

## Evidência e validação

Os testes copiados caracterizam componentes e invariantes de software. Referências Nuked/emu2413/ymfm são comparadores de software, não prova única do silício. Resultados históricos V1 não constituem validação automática da V2; testes/workflows novos precisam executar e ser vinculados ao SHA exato da PR. Presets, fase/seed inicial, divergências EG/PG/PM, MO/RO→DAC e timing não resolvidos permanecem candidatos, OBSERVATION ou UNKNOWN conforme as fontes; nunca são promovidos por mera paridade com o legado.

## Desenvolvimento

Na raiz do workspace:

```sh
cargo fmt --all -- --check
cargo clippy -p sun-sms-ym2413 --all-targets --locked -- -D warnings
cargo test -p sun-sms-ym2413 --all-targets --locked
cargo bench -p sun-sms-ym2413 --bench serial_service --locked
```

O benchmark compara as APIs serial transacional e in-place com 18 slots por rotação, nove canais e uma trace fixa de registradores; as condições iniciais são sintéticas e candidatas. Ele mede apenas o custo de software do serviço serial, não performance integrada, frame pacing, clock físico ou gameplay. Não use o resultado como alegação de fidelidade.

O mixer/resampler existente está em `sun-sms-audio-dsp`. A conexão deste core à máquina SMS deve ser mudança separada, após os contratos de clock, áudio e barramento serem aceitos.
