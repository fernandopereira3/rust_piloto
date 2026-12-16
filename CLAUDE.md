# projeto_piloto (MedFlow)

Protótipo de sistema clínico em **Rust** com o framework **Cot 0.8** (inspirado no Django) e SQLite.

## Como trabalhar aqui

- O dono do projeto vem do **Django** e está aprendendo Rust: responda em português, vá com calma, um passo por vez, e explique o código Rust comparando com o equivalente no Django.
- Prefira mudanças pequenas e explique cada uma antes de seguir para a próxima.
- **Por padrão não edite o backend Rust (`src/*.rs`)**: o dono escreve com a sua orientação para aprender. Só edite quando ele pedir explicitamente naquela tarefa. Templates/HTML pode fazer.
- Registre o que for aprendido/mudado em [estudo.md](estudo.md) (diário de estudo do dono).

## Mapa Django → Cot

| Django | Aqui |
|---|---|
| `models.py` | [src/models.rs](src/models.rs) (`#[model]`) |
| `views.py` | `src/views/<app>.rs` ([src/views.rs](src/views.rs) só declara os módulos com `pub mod`) |
| `urls.py` | `fn router()` em [src/main.rs](src/main.rs) |
| `settings.py` | [config/dev.toml](config/dev.toml) / `config/prod.toml` |
| `forms.Form` | `#[derive(Form)]` |
| `Model.objects.filter(...)` | `query!(Model, $campo == valor).get(&db)` |
| `makemigrations` | `cot migration make` (gera arquivos em `src/migrations/`) |
| `runserver` | `cargo run` (testes do Claude: `cargo run -- -l 8888`, porta 8000 é do dono). o dono usa `bacon serve` (bacon do Rust em `~/.cargo/bin`, antes do `/usr/bin/bacon` Ruby no PATH), que só reinicia ao mudar um arquivo: se o servidor cair por erro de banco e o banco for corrigido por fora, `touch src/main.rs` faz ele subir de novo |
| `templates/` | `templates/` (sintaxe Askama, parecida com Django templates) |

## Estrutura

- "Apps" = módulos em `src/views/<app>.rs` (declarados com `pub mod` em `src/views.rs`), templates em `templates/<app>/`. Ver a nota abaixo sobre por que não são `App` do Cot.
  - `auth`: `/` (login, GET+POST, usa `DatabaseUser` do Cot), `/cadastro/` (só para quem está logado, pelo cartão "Criar acesso" nas Configurações) e `/sair/` (logout); login redireciona para `/controle/` (exibido como **Configurações** nos templates; rota/módulo ainda são `controle`).
  - `controle`, `gestao`, `medico`, `paciente`: `/controle/`, `/gestao/`, `/medico/`, `/paciente/` → `templates/<app>/painel.html`.
- Bases: `templates/base_auth.html` (login/cadastro) e `templates/base_painel.html` (cabeçalho `h-14`, menu lateral `<aside id="sidebar">` com as áreas, e JS compartilhado de médico/gestão; cada página define `renderView()` e `initView()`).
  - Menu lateral: no desktop é fixo em altura total e **totalmente retrátil** (`0px`) via botão no cabeçalho ou `Ctrl+B` (estado salvo em `localStorage`, chave `medflow_2027_sidebar_collapsed`); no celular abre como gaveta deslizante (drawer) pelo botão hambúrguer. Ordem dos itens (o App Paciente e os logs de auditoria ficam em Configurações): **Clínica** (Gestão & Recepção, Médico (PEP), Configurações) e rodapé com **Sair da conta** (`/sair/`). O link ativo é destacado por `marcarAbaAtiva()`. A marca MedFlow no cabeçalho leva a `/controle/`. Página nova = view (com a checagem de login) + rota + link no `<aside>` ou cartão em `controle/painel.html`; app novo também precisa de `pub mod` em `src/views.rs`.
  - `paciente/painel.html` **não** estende `base_painel.html` (é página completa): não tem menu lateral nem link de volta.
- Médico e Gestão não têm mais o seletor "Modo Desktop / Modo Mobile" nem o celular simulado (removidos em 2026-12-11). Só o App do Paciente continua como celular simulado (`.phone-frame-9-16`, definido no próprio `paciente/painel.html`).
- `/gestao/pacientes/` → `templates/gestao/pacientes.html`: cadastro e lista de pacientes renderizados pelo servidor (model `Paciente`), não pelo `localStorage`. Ficha = `/gestao/pacientes/{codigo}/ficha/` (`ficha_paciente` + `paciente_ficha.html`): dados + histórico de consultas (`query!(Agendamento, $paciente == &paciente)` + `montar_linhas`), mais recente primeiro.
- `/gestao/agendamentos/` → `views::gestao::agendamentos_page`/`agendamentos_submit` + `templates/gestao/agendamentos.html`: model `Agendamento` (`ForeignKey<Paciente>`, `ForeignKey<Medico>`, `data_hora: NaiveDateTime`); bloqueia o mesmo médico no mesmo horário. Editar = `/gestao/agendamentos/{codigo}/` (`editar_agendamento`/`editar_agendamento_submit` + `agendamento_editar.html`); os campos do form ficam em `templates/gestao/_campos_agendamento.html` (include usado por agendar e editar, com `editando: Option<LinhaAgenda>`). Status (`status: String`, valores em `models::STATUS`) muda por `POST /gestao/agendamentos/{codigo}/status/` (`mudar_status`); cancelar = status "Cancelado" (não apaga). `horario_ocupado()` recusa **sobreposição** de horários do mesmo médico (início + duração) e ignora cancelados. Duração **fora da tela por enquanto** (2026-12-16, o dono vai refazer de outro jeito): o form não tem mais o campo, agendamento novo grava `duracao: None` (= `DURACAO_PADRAO`, 30 min) e as telas mostram só o horário de início. O campo `duracao: Option<i32>`, `Agendamento::minutos()` e `fim()` continuam no model, usados só pelo `horario_ocupado()`. Paciente é escolhido por texto (`<datalist>` + JS que preenche o `<input type="hidden" name="paciente">` com o `codigo` e mostra os dados dele). Botão "Agendamentos" no topo de `gestao/painel.html`.
- `/controle/medicos/` → `views::controle::medicos_page`/`medicos_submit` + `templates/controle/medicos.html`: mesmo padrão, com o model `Medico` (CRM único). Cartão "Médicos" em `controle/painel.html`.
- `/gestao/` (Agenda do Dia): tabela e cartões renderizados pelo servidor com os agendamentos de hoje (`views::gestao::painel` + `montar_linhas()`, compartilhada com a lista de agendamentos); ações por linha = próxima ação à vista + menu "⋯" (atributo `popover` nativo, posicionado por JS); postam em `/gestao/agendamentos/{codigo}/status/` com `voltar=/gestao/` (só esse valor é aceito, ver `destino()`). O cartão da lista de espera WhatsApp ainda é mockup (`localStorage`).
- O painel do médico ainda é mockup de frontend (Tailwind/Lucide via CDN) com dados no `localStorage`; pacientes, médicos e agendamentos já usam o banco.
- **Login obrigatório**: toda view da clínica (inclusive o POST) começa com `auth: Auth` + `if !auth.user().is_authenticated() { return Redirect::new("/").into_response(); }` (o Cot 0.8 não tem `@login_required`). View nova da clínica precisa disso, e todo template que estende `base_painel.html` precisa do campo `usuario: String` (preenchido com `super::usuario(&auth)`), usado no card "Usuário ativo" da barra lateral. Públicos: `/` (login) e `/paciente/` (App Paciente, área externa).
- Models em `src/models.rs`: `Paciente`, `Medico` (ambos com `#[derive(Debug, Clone)]`: Debug exigido por `ForeignKey`, Clone pela `LinhaAgenda`) e `Agendamento`.
- **Nunca id inteiro em URL ou form**: `Paciente`, `Medico` e `Agendamento` têm `codigo: String` (UUID v4, gerado com `uuid::Uuid::new_v4().to_string()` ao criar), e rotas/forms usam ele (`/gestao/pacientes/{codigo}/`, `Path<String>`, `query!(X, $codigo == codigo)`). O `id` inteiro fica só interno (`ForeignKey`). Sem `#[model(unique)]`: o SQLite recusa `ADD COLUMN ... UNIQUE`. Model novo segue o mesmo padrão.
- **Campo novo obrigatório em tabela existente**: o SQLite recusa `ADD COLUMN NOT NULL` sem default e o Cot 0.8 não tem default; use `Option<T>` ou, só se a tabela estiver vazia, `cot migration rollback` + regerar.
- **Migrações**: o `cot migration make` 0.8 põe um `remove_model(..."projeto_piloto__usuario")` falso em toda migração nova (a tabela já foi apagada na m_0002) e o servidor cai com `no such table: projeto_piloto__usuario`. Depois de todo `make`, apagar esse bloco; se a migração só tiver isso, apagar o arquivo e as 2 linhas dela em `src/migrations.rs`.
- Login/senha ficam só no `DatabaseUser` do Cot (não criar model próprio com senha).
- Nota: o Cot gera migrações por crate, então um segundo `App` com models próprios exigiria outro crate; por isso os "apps" são só módulos.
- `update.py`: script de commit do dono (ruff, `git add .`, mensagem `--tipo: detalhe | data`, push opcional).
