# Relatório de Segurança e Prontidão para OCI — MedFlow (`rust_piloto`)

**Data da auditoria:** 20/12/2026 (revisado em 21/12/2026 com as correções das seções `2.52–2.57` do `estudo.md`)  
**Escopo:** código Rust (`src/`), templates (`templates/`), arquivos estáticos (`static/img/`), configurações (`config/`, `Cargo.toml`, `.gitignore`), scripts auxiliares (`scripts/`), banco local (`data/db.sqlite3`) e código-fonte do framework `cot-0.8.0`.

> **Veredito:** o protótipo tem **boas bases** (Argon2id para senhas, queries parametrizadas, auto-escape do Askama, controle de acesso no servidor em todas as rotas), mas **ainda não está pronto para expor dados reais de pacientes na OCI** sem corrigir os bloqueadores **P0** e os ajustes **P1** abaixo.

---

## 1. Matriz de proteção por tipo de ataque

| Ataque / Risco | Situação | Evidência no código / `cot-0.8.0` |
|---|---|---|
| **SQL Injection** | **Protegido** | As 56 ocorrências de `query!` em `src/` são parametrizadas. Os 4 usos de `db.raw_as_with` em [recepcao.rs](src/views/recepcao.rs#L215) (L215, L451, L471, L558) passam **todos** os valores do usuário por `?` + `escapar_like()` (contra `%`/`_`), usando apenas colunas/expressões fixas (`COLS_PACIENTE`, `COLS_TRIAGEM`, `sql_sem_acento`). Os únicos `ctx.db.raw` sem bind são DDL estático nas migrações `m_0013` e `m_0014`. |
| **XSS (Refletido / Armazenado SSR)** | **Bom** | Askama escapa `{{ ... }}` por padrão; zero usos de `\|safe`; autocomplete monta o DOM com `textContent` ([_campos_agendamento.html](templates/recepcao/_campos_agendamento.html)). |
| **DOM XSS (client-side)** | **Vulnerável (baixo hoje, alto se evoluir)** | Uso de `innerHTML` sem escape em [controle/painel.html](templates/controle/painel.html#L95) (`state.auditLogs`), [paciente/painel.html](templates/paciente/painel.html#L772) (10 pontos lendo `localStorage`: L553, L554, L769, L772, L787, L799, L815, L895, L932, L947, L1017, L1028, L1085) e [medico/painel.html](templates/medico/painel.html#L394) (`cidOptions`). |
| **CSRF** | **Parcial / Insuficiente** | O Cot 0.8 **não tem middleware CSRF**; nenhum form `POST` (nem o `fetch()` de receita em [medico/painel.html](templates/medico/painel.html#L361)) envia token. A proteção atual depende só de `SameSite=Strict` padrão do cookie de sessão no Cot, que não cobre *login CSRF*, subdomínios *same-site*, navegadores antigos nem logout via `GET /sair/`. |
| **Session Fixation** | **Protegido** | `Auth::login()` chama `session.cycle_id()` e `Auth::logout()` chama `session.flush()` em `cot-0.8.0/src/auth.rs` (L898–L922). |
| **Roubo de Cookie / Sessão** | **Parcial** | Em `cot-0.8.0/src/config.rs`, os padrões são `http_only = true`, `same_site = SameSite::Strict` e `secure = true` (`config/dev.toml` desliga com `secure = false`). Pontos fracos: `expiry` padrão é `OnSessionEnd` (sem expiração por inatividade no servidor) e o cookie usa o nome genérico `id` (sem prefixo `__Host-`). |
| **Quebra de senha / Hash fraco** | **Algoritmo bom / Política fraca** | `DatabaseUser` usa **Argon2id** (`m=19456, t=2, p=1`) e invalida sessões antigas via `session_auth_hash` ao trocar senha. Porém a política aceita qualquer senha com ≥ 8 caracteres (sem bloquear senhas comuns) e o banco atual contém contas criadas com `medflow123` ([scripts/popular.py](scripts/popular.py#L14)). |
| **Enumeração de usuários (timing)** | **Protegido** | `DatabaseUser::authenticate()` calcula um hash *dummy* quando o usuário não existe (`cot-0.8.0/src/auth/db.rs`, L350). |
| **Força bruta / Credential stuffing** | **Ausente** | Sem rate limit, sem backoff/bloqueio temporário e sem MFA em `POST /`, `POST /senha/` ou nos endpoints JSON. |
| **Clickjacking** | **Ausente** | Cot 0.8 não envia `X-Frame-Options: DENY` nem `Content-Security-Policy: frame-ancestors 'none'`. |
| **Cabeçalhos de segurança HTTP** | **Ausente** | Não há emissão de `Strict-Transport-Security`, `Content-Security-Policy`, `X-Content-Type-Options`, `Referrer-Policy` ou `Permissions-Policy`. |
| **Open Redirect / CRLF** | **Bom (com endurecimento simples)** | `volta()` ([auth.rs](src/views/auth.rs#L212)) e `destino()` ([recepcao.rs](src/views/recepcao.rs#L1002)) impedem redirecionamento para domínios externos. Recomendado validar `destino()` com formato `/medico/<uuid>/` (sem `..`/`?`/`#`) e rejeitar `#`/caracteres de controle em `volta()`. |
| **Broken Access Control / IDOR** | **Bom (revisar mínimo privilégio LGPD)** | Todas as rotas (exceto `/` e `/paciente/`) checam permissão no servidor e usam UUID `codigo`. **Atualizado em 21/12:** `mudar_status()` ([recepcao.rs](src/views/recepcao.rs#L832)) agora impõe a máquina de estados (`pode_ir_para_com_chamada`), bloqueia 2º chamado antes de `Atendido`, e `documento_receita()` exige autoria exata da consulta. Ponto restante: médicos e recepcionistas acessam histórico de **todos** os pacientes (escolha atual do protótipo; revisar sob a ótica do mínimo privilégio da LGPD). |
| **Supply Chain (CDNs externos)** | **Vulnerável** | Templates base carregam `https://cdn.tailwindcss.com` (Play CDN, não recomendado em produção) e `https://unpkg.com/lucide@latest` (versão flutuante `@latest`) **sem `integrity` (SRI)**, além de `fonts.googleapis.com` (envia IP/Referer ao Google). |
| **DoS / Esgotamento de recursos** | **Parcialmente mitigado** | **Atualizado em 21/12:** polling de 5 s substituído por SSE (`/recepcao/eventos/`, evento sem PII + heartbeat 25 s), `pacientes_dos_agendamentos()`/`triagens_dos_agendamentos()` eliminaram `objects().all()` das telas do dia e `/recepcao/pacientes/` foi paginada no servidor (`LIMIT`/`OFFSET` sem busca). **Pendentes:** (1) Cot 0.8 lê o corpo em `body.into_bytes()` (`cot-0.8.0/src/form.rs:371`) sem limite explícito no framework (cobrir no Nginx); (2) faltam limites máximos server-side nos campos de texto (`Prontuario`, `Receita`, `Triagem`, `Paciente`); (3) falta paginação em `/controle/medicos/` e `/controle/acessos/` (e busca textual `?q=` em `pacientes/`/`agendamentos/` ainda varre os registros). |
| **Race Conditions / Integridade** | **Vulnerável** | (1) `cadastro_submit` ([auth.rs](src/views/auth.rs#L126)) grava `Funcao` e `Perfil` **antes** de `DatabaseUser::create_user` sem transação — se `create_user` falhar, ficam registros órfãos (risco de herdar função se o login for criado depois); (2) `gravar_funcoes` ([controle.rs](src/views/controle.rs#L61)) faz `delete` + `save` em loop sem transação; (3) `horario_ocupado` ([recepcao.rs](src/views/recepcao.rs#L799)) e `mudar_status` sofrem janela TOCTOU para *double-booking* ou transição concorrente. |
| **Cache de dados clínicos** | **Ausente** | Falta `Cache-Control: no-store` em respostas autenticadas, ficha, receita e JSONs (risco em computadores compartilhados ou proxies). |
| **Path Traversal / Upload / SSRF / XXE / Deserialização** | **N/A hoje (limpo)** | Estáticos são embutidos no binário via `include_bytes!`; não há upload, chamadas HTTP de saída nem parser XML no servidor. Os 5 SVGs em `static/img/` não contêm `<script>` nem links externos. |
| **Tabnabbing (`target="_blank"`)** | **Protegido** | Os 3 links `target="_blank"` já possuem `rel="noopener"` (pode reforçar com `noopener noreferrer`). |
| **Auditoria / Rastreabilidade (LGPD & CFM)** | **Ausente** | A tabela *"Logs de Auditoria Imutáveis (LGPD & CFM)"* em [controle/painel.html](templates/controle/painel.html#L72) usa apenas `localStorage` no navegador; não há log de auditoria real no servidor. |
| **Segredos e dados de teste** | **Crítico (pré-deploy)** | (1) `secret_key` está commitada em [config/dev.toml](config/dev.toml#L1) (nunca reutilizar na OCI); (2) [data/db.sqlite3](data/db.sqlite3) atual possui 8 usuários (incluindo contas de teste com `medflow123`: `recepcao`, `gerente`, `tv`, `dra.maria`, `dr.lucas`) e 20.000 pacientes sintéticos; (3) [data/backup-2026-12-19.sqlite3](data/backup-2026-12-19.sqlite3) está dentro da pasta do app; (4) `scripts/convenios_xml.py` exporta PII/PHI em texto puro. |

---

## 2. Plano de correção priorizado

### P0 — Bloqueadores (resolver antes de expor na internet / OCI)

1. **Criar `config/prod.toml` próprio no servidor** (fora do Git, `chmod 600`):
   - `secret_key` aleatória e exclusiva (`openssl rand -hex 32`), diferente de `config/dev.toml`.
   - `debug = false` e `live_reload.enabled = false`.
   - `[middlewares.session]` com `secure = true`, `http_only = true`, `same_site = "strict"`, `name = "__Host-session"` e `expiry = "1h"` (ou `"8h"` conforme a operação da clínica).
   - `[client_ip] proxies = ["127.0.0.1/32"]` para confiar apenas no proxy reverso local e não em `X-Forwarded-For` enviado diretamente por clientes.
2. **Banco limpo em produção:** não subir `data/db.sqlite3` de desenvolvimento, não subir `data/backup-2026-12-19.sqlite3` e não levar `scripts/popular.py` para o servidor. Criar apenas os usuários reais com senhas fortes.
3. **Proxy reverso obrigatório com HTTPS (Caddy ou Nginx):**
   - Rodar o binário Cot escutando **somente** em `127.0.0.1:8080` (nunca `0.0.0.0`).
   - Emitir headers de segurança, `Cache-Control: no-store` nas rotas autenticadas, limite de corpo (`1m`), timeouts contra Slowloris e rate limit em `POST /`, `POST /senha/` e `/recepcao/buscar-pacientes/`.
4. **Firewall na OCI (VCN Security List / NSG + firewall do SO):**
   - Expor publicamente apenas `80/tcp` (redirecionamento para HTTPS) e `443/tcp`.
   - Restringir `22/tcp` (SSH) ao seu IP fixo ou usar **OCI Bastion**; somente chave SSH, sem login por senha e sem `root`.
   - Não expor banco nem a porta interna da aplicação.
5. **Build de produção seguro:** compilar com `cargo build --release` e restringir `LiveReloadMiddleware` com `#[cfg(debug_assertions)]` em [src/main.rs](src/main.rs#L98).
6. **Fechar ou isolar `/paciente/` público:** hoje é um mockup client-side sem autenticação que exibe *"Tempo Real • LGPD & CFM"*. Remover, restringir ou deixar explícito que é apenas demonstração antes do deploy.

### P1 — Alta prioridade (correções no código antes de dados reais)

1. **CSRF em profundidade:** adicionar middleware validando `Origin`/`Sec-Fetch-Site` + token CSRF por sessão em todo `POST` (incluindo o `fetch()` de receita em [medico/painel.html](templates/medico/painel.html#L361)). Trocar `GET /sair/` para `POST /sair/` ([src/main.rs](src/main.rs#L71), [auth.rs](src/views/auth.rs#L157), [base_painel.html](templates/base_painel.html#L381)).
2. **Transações e ordem de gravação:**
   - Em `cadastro_submit` ([auth.rs](src/views/auth.rs#L126)): criar `DatabaseUser` **antes** de gravar `Funcao`/`Perfil`/`Medico`, tudo dentro de transação.
   - Envolver `gravar_funcoes` e `acessos_submit` ([controle.rs](src/views/controle.rs#L61)) em transação.
   - ~~Normalizar/validar `username` (sem espaços, caracteres inválidos ou ambíguos).~~ **Resolvido em 21/12 (`validar_username()` em `auth.rs`).**
   - Em `horario_ocupado` ([recepcao.rs](src/views/recepcao.rs#L799)) e `mudar_status`, usar verificação transacional / atômica para evitar *double-booking* e transições concorrentes.
3. **Máquina de estados e validação de entrada no backend:**
   - ~~Definir explicitamente quais transições de `STATUS` são válidas em `mudar_status`.~~ **Resolvido em 21/12 (`transicoes_de_com_chamada()` / `pode_ir_para_com_chamada()` em `models.rs`).**
   - Impor limites máximos de caracteres no servidor para todos os formulários (`nome`, `observacao`, `subjetivo`, `objetivo`, `avaliacao`, `plano`, `cid`, `medicamento`, `posologia`, campos de `Triagem`).
   - Endurecer política de senha (ex.: mínimo 10–12 caracteres ou bloqueio de senhas comuns).
4. **Remover CDNs não fixados:**
   - Compilar o CSS do Tailwind em arquivo estático dentro de `static/` (remover `cdn.tailwindcss.com`).
   - Baixar e servir `lucide` localmente em `static/` (ou fixar versão exata com `integrity="sha384-..."`).
   - Avaliar hospedar a fonte `Inter` localmente para permitir CSP estrita sem `'unsafe-inline'`/`'unsafe-eval'` e sem tráfego para o Google.
5. **Eliminar `innerHTML` arriscado:** migrar os pontos de [controle/painel.html](templates/controle/painel.html#L95), [paciente/painel.html](templates/paciente/painel.html) e [medico/painel.html](templates/medico/painel.html#L394) para `createElement` + `textContent`.
6. ~~**Corrigir `objects().all()` no polling e adicionar paginação:**~~ **Parcialmente resolvido em 21/12:**
   - ~~Em [recepcao.rs](src/views/recepcao.rs#L59), `estado_do_dia()` e `painel()` não devem carregar todos os pacientes do banco; buscar apenas os registros referenciados.~~ **Feito (`pacientes_dos_agendamentos()`, `triagens_dos_agendamentos()` e SSE `/recepcao/eventos/`).**
   - ~~Paginação em `/recepcao/pacientes/`.~~ **Feita (`POR_PAGINA = 50`, `LIMIT`/`OFFSET` sem busca).** Pendente apenas em `/controle/medicos/` e `/controle/acessos/`.
7. **Status HTTP adequados nas APIs JSON:** retornar `401`/`403` (em vez de redirect `303`) em `/recepcao/estado-do-dia/`, `/recepcao/buscar-pacientes/` e `/recepcao/agenda-medico/`. (O endpoint SSE `/recepcao/eventos/` já retorna `403`.)
8. **Endurecer redirects internos:** em `volta()` ([auth.rs](src/views/auth.rs#L212)) rejeitar `#` e caracteres de controle; em `destino()` ([recepcao.rs](src/views/recepcao.rs#L1002)) validar o formato `/medico/<uuid>/` (sem `..`, `?`, `#`, `\`).

### P2 — Média prioridade, LGPD e operação na OCI

1. **Log de auditoria real no servidor (append-only):** registrar login, falhas de login, troca de senha, alteração de funções, cadastro/edição/visualização de paciente, leitura de prontuário e emissão/impressão de receita, com `usuario`, `ip` real, `data_hora` e `codigo` do registro.
2. **Minimização na tela de Chamados (`/recepcao/chamados/`):** evitar exibir `convenio` na TV da recepção; avaliar exibir apenas primeiro nome + inicial ou senha numérica.
3. **Endurecimento do SO e da execução na OCI:**
   - Usuário de sistema dedicado sem shell e sem privilégios para rodar o binário via `systemd`.
   - Instalar e rodar `cargo audit` antes de cada deploy (ainda não está instalado no ambiente atual).
   - Ativar atualizações automáticas de segurança (`unattended-upgrades`) e **Fail2ban** para SSH e tentativas repetidas de login.
   - Agendar limpeza periódica de sessões expiradas na tabela `cot__session`.
4. **Backups seguros:**
   - Usar `sqlite3 data/db.sqlite3 ".backup '/caminho/backup.sqlite3'"` (não usar `cp` com o banco aberto).
   - Criptografar os backups (ex.: `age` ou `gpg`) antes de enviar para um bucket privado no **OCI Object Storage** com versionamento/retenção.
   - Se o volume ou a concorrência crescer, migrar de SQLite para PostgreSQL (já suportado pelo Cot 0.8).
5. **Dados reais e conformidade clínica:** ~~trocar endereço, telefone e CNPJ de exemplo em `receita_imprimir.html`~~ (**resolvido em 21/12 via `/controle/clinica/`**); validar exigências do CFM/LGPD (inclusive assinatura digital ICP-Brasil caso a clínica deixe de imprimir e assinar manualmente).

---

## 3. Modelos de configuração para a OCI

### 3.1 `config/prod.toml` (exemplo base — não commitar)

```toml
debug = false
register_panic_hook = false
secret_key = "<GERAR_COM_openssl_rand_-hex_32>"

[database]
url = "sqlite:///opt/medflow/data/db.sqlite3?mode=rwc"

[auth_backend]
type = "database"

[middlewares]
live_reload.enabled = false

[middlewares.session]
secure = true
http_only = true
same_site = "strict"
name = "__Host-session"
expiry = "1h"

[middlewares.session.store]
type = "database"

[client_ip]
proxies = ["127.0.0.1/32"]

[static_files]
rewrite = "query_param"
cache_timeout = "1year"

[email.transport]
type = "console"
```

> **Nota:** `same_site = "strict"` está confirmado no `cot-0.8.0` (`rename_all = "snake_case"`). Antes de liberar o domínio, valide o arquivo com `./projeto_piloto -c prod check` (comando nativo do Cot).

### 3.2 Nginx (proxy reverso com TLS, headers, limites e rate limit)

```nginx
limit_req_zone $binary_remote_addr zone=login_limit:10m rate=5r/m;
limit_req_zone $binary_remote_addr zone=api_limit:10m rate=30r/m;

server {
    listen 80;
    server_name <SEU_DOMINIO>;
    return 301 https://$host$request_uri;
}

server {
    listen 443 ssl http2;
    server_name <SEU_DOMINIO>;

    ssl_certificate     /etc/letsencrypt/live/<SEU_DOMINIO>/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/<SEU_DOMINIO>/privkey.pem;
    ssl_protocols       TLSv1.2 TLSv1.3;

    client_max_body_size 1m;
    client_body_timeout 10s;
    client_header_timeout 10s;
    send_timeout 15s;

    add_header Strict-Transport-Security "max-age=31536000; includeSubDomains" always;
    add_header X-Content-Type-Options "nosniff" always;
    add_header X-Frame-Options "DENY" always;
    add_header Referrer-Policy "strict-origin-when-cross-origin" always;
    add_header Permissions-Policy "camera=(), microphone=(), geolocation=()" always;
    # Ajustar a CSP após remover os CDNs (Tailwind/Lucide/Fonts) ou listar apenas as origens necessárias
    add_header Content-Security-Policy "default-src 'self'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'" always;

    location = / {
        limit_req zone=login_limit burst=5 nodelay;
        add_header Cache-Control "no-store" always;
        proxy_pass http://127.0.0.1:8080;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }

    location /recepcao/buscar-pacientes/ {
        limit_req zone=api_limit burst=10 nodelay;
        add_header Cache-Control "no-store" always;
        proxy_pass http://127.0.0.1:8080;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }

    location /recepcao/eventos/ {
        proxy_pass http://127.0.0.1:8080;
        proxy_http_version 1.1;
        proxy_set_header Connection "";
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        proxy_buffering off;
        proxy_cache off;
        proxy_read_timeout 1h;
    }

    location /static/ {
        proxy_pass http://127.0.0.1:8080;
        proxy_set_header Host $host;
    }

    location / {
        add_header Cache-Control "no-store" always;
        proxy_pass http://127.0.0.1:8080;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}
```

### 3.3 `systemd` (`/etc/systemd/system/medflow.service`)

```ini
[Unit]
Description=MedFlow (Cot 0.8)
After=network.target

[Service]
Type=simple
User=medflow
Group=medflow
WorkingDirectory=/opt/medflow
ExecStart=/opt/medflow/projeto_piloto -c prod -l 127.0.0.1:8080
Restart=on-failure
RestartSec=3

NoNewPrivileges=true
ProtectSystem=strict
ProtectHome=true
PrivateTmp=true
ReadWritePaths=/opt/medflow/data

[Install]
WantedBy=multi-user.target
```

---

## 4. Checklist final pré-deploy

- [ ] `config/prod.toml` criado só na OCI (`chmod 600`), com `secret_key` nova, `debug = false`, `live_reload.enabled = false` e `secure = true`, validado com `./projeto_piloto -c prod check` (e serviço iniciado com `-c prod`, nunca sem essa flag, pois o padrão é `dev`).
- [ ] `data/db.sqlite3` de produção limpo (sem contas de `popular.py` e sem `data/backup-2026-12-19.sqlite3`).
- [ ] `cargo build --release` e `cargo audit` executados sem vulnerabilidades críticas.
- [ ] `LiveReloadMiddleware` isolado com `#[cfg(debug_assertions)]` em `src/main.rs`.
- [ ] Proxy reverso com HTTPS, HSTS, CSP, `X-Frame-Options`, `nosniff`, `Cache-Control: no-store`, `client_max_body_size 1m` e rate limit ativos.
- [ ] VCN/NSG na OCI e firewall do SO liberando apenas `80`, `443` e `22` (restrito ao seu IP / Bastion).
- [ ] Aplicação escutando somente em `127.0.0.1:8080` e rodando como usuário `medflow` (não-root).
- [ ] `/paciente/` público removido ou protegido.
- [ ] CSRF com token por sessão + `POST /sair/` implementados.
- [ ] Transações adicionadas em `cadastro_submit`, `gravar_funcoes`, `acessos_submit` e agendamentos.
- [ ] CDNs externos substituídos por assets locais (ou fixados com SRI) e `innerHTML` substituído por DOM seguro.
- [ ] Backup diário com `sqlite3 .backup` + criptografia + envio para OCI Object Storage testado (inclusive restauração).
- [ ] Log de auditoria real no servidor planejado/ativo para conformidade LGPD/CFM.
