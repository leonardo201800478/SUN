# Política de Compatibilidade de Software — YM2413 (OPLL) no SUN V2

- **Data:** 30/12/2026
- **Escopo:** Suporte configurável ao YM2413 (OPLL) no runtime SMS V2 (`sun-sms-ym2413`, `sun-sms-machine`, `sun-sms-runtime`, `sun-sms-audio-dsp`, `sun-sms-audio-session`, `apps/desktop`).
- **Classificação de evidência:** `OBSERVATION` / política de compatibilidade de software e configuração de emulação. **Nunca** constitui prova de identidade física de console ou revisão de placa.

## 1. Separação obrigatória de identidades

O SUN V2 separa explicitamente cinco conceitos distintos:

1. **Identidade da ROM:** hash (SHA-256 / SHA-1 / CRC-32), cabeçalho opcional `"TMR SEGA"` e classificação de mapper.
2. **Compatibilidade FM do software:** capacidade da ROM (comercial, tradução, hack ou homebrew) de utilizar o protocolo YM2413 (`$F0`/`$F1`/`$F2`).
3. **Identidade física do console:** modelo e revisão física da placa (permanece `UNKNOWN` quando não comprovada).
4. **Disponibilidade do dispositivo FM virtual (`FmDeviceMode`):** configuração explícita de emulação (`Off`, `Auto`, `On`).
5. **Perfil temporal e regional (`SmsSoftwareProfile`):** região de vídeo/clock (`NTSC-J`, `NTSC Export`, `PAL Europa`, `PAL-M Brasil`, `SMS1`, `SMS2`).

**Regra normativa:** a região da ROM ou do perfil **nunca** é usada isoladamente para bloquear ou exigir FM. Uma ROM PAL, PAL-M, NTSC Export, hack ou homebrew sem cabeçalho pode utilizar o YM2413 virtual normalmente.

## 2. Modos de operação (`FmDeviceMode`)

| Modo | Dispositivo virtual YM2413 | Comportamento `$F0`/`$F1`/`$F2` | Uso típico |
|---|---|---|---|
| `Off` (`Desligado`) | Desconectado (`None`) | `$F0-$F2` sem efeito; leitura `$F2` cai no caminho padrão (sem detecção FM). Somente PSG. | Execução estritamente PSG-only. |
| `Auto` (`Automático`, padrão) | Disponibilizado em qualquer região | Jogos que implementam o protocolo detectam `$F2` (nibble baixo `D3-D0`) e escolhem FM (`1`) ou FM+PSG (`3`); jogos sem FM mantêm `$F2 = 0` e tocam somente PSG. | Uso geral (ROMs comerciais, traduções, hacks e homebrew compatíveis). |
| `On` (`Ativado`) | Disponibilizado explicitamente | Mesmo sem cadastro prévio de hash ou ativação de `$F2`, força saída híbrida FM+PSG no mixer. | Teste de hacks, homebrew e ROMs desconhecidas que escrevem direto em `$F0/$F1`. |

## 3. Detecção dinâmica de utilização (`FmUsageObservation`)

O `SmsMachine` registra sob os contratos de I/O o uso real das portas `$F0` (`address_writes`), `$F1` (`data_writes`), `$F2` escrita (`control_writes`, `fm_output_enabled_observed`) e `$F2` leitura (`control_reads`).

- **Política anti-falso-positivo:** uma única escrita isolada em `$F0`, `$F1` ou `$F2` **não** confirma compatibilidade FM (`fm_usage_confirmed() == false`).
- `fm_usage_confirmed()` retorna `true` somente quando há:
  - ao menos um par real de escrita de registrador (`address_writes >= 1 && data_writes >= 1`), **ou**
  - uma sequência real de detecção e ativação em `$F2` (`control_reads >= 1 && control_writes >= 1 && fm_output_enabled_observed`).

## 4. CHRONOS, ADR-0014 e snapshot/replay

- CHRONOS permanece a autoridade temporal única: o YM2413 avança exclusivamente por ciclos de entrada fornecidos por CHRONOS (`/72`, alinhado exatamente com o divisor `/16` do PSG).
- Os clocks regionais do runtime (`profile_z80_clock_hz`) são preservados para cada perfil (`3.579.545 Hz` NTSC / `3.575.611 Hz` PAL-M / `3.546.893 Hz` PAL).
- Sob `AudioProcessingMode::Disabled` (ADR-0014), os clocks de síntese do PSG e do YM2413 são eliminados sem alterar CPU, CHRONOS ou o readback observável de `$F2`.
- `FmDeviceMode`, `FmUsageObservation`, `fm_audio_control` e `SmsYm2413SnapshotV1` são serializados integralmente em `SmsMachineSnapshotV3`, garantindo equivalência determinística entre execução contínua, particionada e snapshot/restore em todos os perfis admitidos.
