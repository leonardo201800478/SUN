# SUN V2 — arquitetura de input, periféricos modernos e extensões opcionais

**Status:** proposta técnica revisada — NÃO APROVADA como ADR ou autorização de implementação.  
**Origem:** Parte II de `CHRONOS R4 Adversarial Review and Input_Enhanced Architecture Specification.md`, reinterpretada sob os contratos e as restrições vigentes do SUN V2.  
**Escopo atual:** camada host/input para o SMS. Nenhum novo console será iniciado nesta frente. SG-1000 permanece posterior à estabilização do SMS; outros perfis dependem de suas próprias fases e gates.

## 1. Objetivo e limites

Definir uma arquitetura que permita usar controles modernos — analógicos, gatilhos, giroscópio, acelerômetro e haptics — sem confundir capacidades do controle/host com hardware original do console.

A emulação fiel continua sendo o modo padrão. Recursos modernos podem alimentar um periférico que o jogo realmente suporta ou uma extensão explicitamente opcional. Eles não podem alterar silenciosamente o comportamento do hardware emulado, a ROM, o estado temporal ou a sequência determinística de entradas.

Este documento não aprova implementação de produção CHRONOS/V2 antes de R5. Também não amplia o escopo de consoles desta etapa.

## 2. Separação de camadas proposta

### 2.1 Host Device Backend

Responsabilidades:
- enumerar e identificar controles USB/Bluetooth;
- detectar capacidades reais do dispositivo (botões, eixos, gatilhos, sensores e motores hápticos);
- receber eventos de conexão/desconexão (*hot-plug*);
- ler mouse, teclado, gamepad e sensores;
- executar saída de rumble/haptics quando suportada.

SDL3 permanece sujeito à auditoria prevista no projeto. A disponibilidade de uma capacidade deve ser detectada por dispositivo e plataforma; não presumir suporte uniforme.

### 2.2 Device Profiles e Input Mapping

Responsabilidades:
- associar controles físicos a controles lógicos;
- configurar deadzone, sensibilidade, curva de resposta, inversão e calibração;
- mapear eixos e gatilhos para ações digitais ou analógicas;
- manter perfis por dispositivo e por jogo, com remapeamento explícito.

A configuração pode usar valores amigáveis à GUI, mas a amostra que cruza para o core deve ser normalizada/quantizada para representação determinística. A escala exata e o formato serializado ainda precisam de decisão técnica.

### 2.3 Deterministic Input Ingress

Responsabilidades:
- converter eventos do host em registros imutáveis aceitos pelo emulador;
- atribuir sequência lógica estável e instante virtual de admissão conforme contrato aprovado;
- registrar os valores aceitos no replay;
- entregar ao dispositivo emulado o estado de entrada válido no instante de leitura do barramento/porto.

**Separação obrigatória de relógios:** timestamp monotônico do host serve para diagnóstico, ordenação de chegada e métricas de latência; não é, por si só, timestamp do tempo virtual CHRONOS. A atribuição de instante virtual precisa ser explícita e reproduzível.

Não adotar a regra “ler o estado mais recente do controle diretamente no instante de leitura de I/O” se esse estado ainda não foi admitido e registrado na linha causal. A chegada de um evento HID não pode produzir resultados diferentes apenas porque uma thread do host foi escalonada em outro instante. Replay deve reproduzir a sequência de entradas efetivamente aceita, não consultar dispositivos físicos novamente.

### 2.4 Console Peripheral Adapter

Traduz controles lógicos para o protocolo do periférico do perfil emulado. Para a etapa atual, limitar-se aos periféricos SMS necessários aos jogos-alvo e sustentados por documentação/testes. Um stick moderno pode:
- mapear-se para direções digitais;
- alimentar um periférico analógico original quando o jogo e o perfil SMS realmente o suportarem;
- servir como fonte de movimento para uma mira virtual, quando aplicável.

Não declarar que um console possui analógico, rumble ou sensor apenas porque o controle moderno os fornece.

### 2.5 Haptics Output Backend

Rumble é uma saída do host, não uma entrada nem um relógio de máquina. O core não deve chamar SDL3, vibrar motores ou aguardar duração física de um efeito.

Qualquer intenção háptica deve ter identidade estável, amplitude/parâmetros normalizados e política explícita de emissão. Restore, replay, retry e eventual Run-Ahead não podem duplicar efeitos externos. A entrega ao dispositivo ocorre fora do caminho temporal e não pode bloquear ou alterar CHRONOS.

Como o controle SMS original não define rumble nativo, haptics para jogos SMS deve ser tratado como extensão opcional, não como emulação fiel do console.

## 3. Controles analógicos

- Eixos e gatilhos devem ser capturados com calibração por dispositivo.
- Deadzone, curva, sensibilidade e inversão são configuração do host/mapeamento, não comportamento do hardware emulado.
- A representação que entra no replay deve ser quantizada e estável entre execuções.
- O fallback digital deve ser explícito e configurável.
- O mapeamento para periférico analógico SMS só deve ser ativado quando o título/perfil usar esse periférico e sua semântica estiver documentada.

O mapeamento direto de analógicos para endereços arbitrários de RAM por jogo não é emulação de periférico. Se futuramente desejado, deve ser uma extensão separada, vinculada ao hash da ROM e desabilitada por padrão.

## 4. Giroscópio e acelerômetro

Sensores são fontes de entrada do host. A camada deve oferecer:
- calibração/neutralização;
- recenter explícito;
- deadzone e filtragem de ruído;
- sensibilidade e inversão por eixo;
- ativação opcional por botão/gatilho;
- mapeamento para mira virtual ou eixos lógicos.

Não assumir que todos os gamepads expõem os mesmos sensores ou a mesma orientação de eixos. A camada host converte a amostra para formato determinístico antes de admiti-la no replay. O core não deve consumir diretamente valores flutuantes dependentes do driver.

A combinação de mouse, analógico e giroscópio não deve ser sempre aditiva por padrão. Prioridade, pesos e modo de combinação precisam ser configuráveis e testados para evitar conflito de fontes.

## 5. Pistola virtual e mira

Uma mira virtual pode combinar mouse absoluto, analógico relativo e giroscópio, com calibração e recenter. A mira visual deve ser overlay de apresentação WGPU, fora do framebuffer nativo do console.

Para o SMS, o alvo é o comportamento do periférico Light Phaser conforme documentação e testes específicos. O host pode fornecer coordenadas e gatilho, mas o adaptador deve convertê-los para o comportamento observável do periférico emulado.

**Não adotar como modo fiel a injeção direta de H-Counter/V-Counter ou latch/IRQ apenas a partir de `(x,y)`.** Essa proposta do relatório pula a semântica do periférico e exige evidência primária antes de qualquer adoção. Não prometer compatibilidade universal ou resposta “100%” sem matriz de jogos e testes.

Suporte a Menacer, Justifier, Virtua Gun ou pistolas de outros consoles não faz parte desta frente SMS.

## 6. Extensões opcionais (`chronos-enhance` — nome provisório)

A ideia de uma camada de extensão por hash de ROM pode ser avaliada separadamente, sem contaminar o modo fiel.

Possíveis usos futuros:
- perfis de controle específicos de um jogo;
- memory watches somente leitura para produzir eventos hápticos;
- mapeamentos especiais de analógico para jogos sem suporte nativo.

Condições mínimas antes de qualquer implementação:
- desabilitada por padrão;
- perfil associado a CRC32 e hash forte da ROM, com validação contra colisões/identidade;
- regras declarativas, versionadas e reproduzíveis;
- nenhuma escrita silenciosa em ROM/RAM;
- eventos hápticos com identidade e deduplicação;
- integração com snapshot/replay e com a política de efeitos externos;
- testes por jogo, sem alegar comportamento de hardware original.

Parser RetroArch `.cht` não está aprovado. Seu escopo, semântica de memory watch, licença/formato, compatibilidade e superfície de segurança precisam de análise própria. Remoção de limite de sprites por scanline é melhoria visual/de hardware separada, não funcionalidade de input.

## 7. Polling, latência e concorrência

A faixa de 1.000–8.000 Hz mencionada no relatório é hipótese de experimentação, não requisito. Não fixar frequência, criar thread dedicada ou escolher ring buffer lock-free antes da auditoria SDL3 e de medições.

A avaliação futura deve separar:
- latência física/evento até admissão;
- latência de admissão até leitura pelo emulador;
- input-to-photon;
- perda/reordenação de eventos;
- custo CPU e jitter;
- determinismo entre repetições e escalonamentos distintos.

Concorrência segura e determinismo são propriedades diferentes. O ponto de ingestão precisa serializar eventos aceitos e preservar sua ordem lógica. Nenhuma thread de input, áudio, vídeo ou host avança o tempo virtual.

## 8. Propostas de host que não fazem parte do contrato de input

- **VRR:** a apresentação pode consumir frames no ritmo do host/monitor; não pode comandar nem corrigir o relógio virtual CHRONOS.
- **Servo PI de áudio:** pode ser estudado exclusivamente no resampler/saída host, sem alterar fase, clock ou estado do PSG/FM. Não é requisito aprovado.
- **HDR/PQ e máscaras:** transformação de apresentação/shader, sem modificar framebuffer nativo ou estado de máquina.
- **Run-Ahead de 1–2 frames e seis slots de save state:** não aprovados. Dependem de snapshot integral, replay determinístico e supressão/deduplicação de efeitos externos; os snapshots candidate-local P-D/P-E não os habilitam.

## 9. Ordem de trabalho e gates

1. Concluir R4 com revisão, triagem e aceitação formal; R5 continua bloqueado até então.
2. Após R5, integrar primeiro a fatia vertical SMS prevista no roadmap, com input digital determinístico suficiente para os cenários de validação.
3. Após a máquina SMS funcional e estável, detalhar e validar o suporte aos periféricos SMS usados pelos jogos-alvo.
4. Só então especificar mapeamento analógico moderno, mira virtual/gyro e haptics opcionais, cada qual com matriz de compatibilidade, testes e métricas.
5. Nenhuma feature de input poderá alterar a autoridade temporal, contornar a semântica do periférico ou transformar UNKNOWN em FACT.

## 10. Questões em aberto

- Quais jogos SMS exigem cada periférico e quais protocolos/tempos são sustentados por fontes primárias?
- Quais dispositivos SDL3 e plataformas expõem sensores e haptics de forma consistente?
- Qual formato inteiro e versão de schema serão usados para eixos, gatilhos e coordenadas no replay?
- Como o contrato de ingestão associa eventos externos a instantes virtuais sem depender do escalonamento do host?
- Qual política de deduplicação e publicação de haptics vale após restore, replay e Run-Ahead?
- Um parser `.cht` oferece benefício suficiente para justificar sua superfície de segurança e manutenção?

Essas questões devem ser respondidas por documentação, testes discriminantes e ADRs próprios. Este documento é uma proposta de arquitetura; não altera R1, não aprova R4/R5 e não autoriza implementação de produção.
