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
| `views.py` | [src/views.rs](src/views.rs) |
| `urls.py` | `fn router()` em [src/main.rs](src/main.rs) |
| `settings.py` | [config/dev.toml](config/dev.toml) / `config/prod.toml` |
| `forms.Form` | `#[derive(Form)]` |
| `Model.objects.filter(...)` | `query!(Model, $campo == valor).get(&db)` |
| `makemigrations` | `cot migration make` (gera arquivos em `src/migrations/`) |
| `runserver` | `cargo run` (testes do Claude: `cargo run -- -l 8888`, porta 8000 é do dono). `bacon serve` reiniciaria sozinho, mas o bacon do Rust **não está instalado**: `/usr/bin/bacon` é um programa Ruby homônimo |
| `templates/` | `templates/` (sintaxe Askama, parecida com Django templates) |

## Estrutura

- "Apps" = módulos em `src/views/<app>.rs` (declarados com `pub mod` em `src/views.rs`), templates em `templates/<app>/`. Ver a nota abaixo sobre por que não são `App` do Cot.
  - `auth`: `/` (login, GET+POST, usa `DatabaseUser` do Cot) e `/cadastro/`; login redireciona para `/controle/` (exibido como **Configurações** nos templates, com cartões para as 3 áreas; rota/módulo ainda são `controle`).
  - `controle`, `gestao`, `medico`, `paciente`: `/controle/`, `/gestao/`, `/medico/`, `/paciente/` → `templates/<app>/painel.html`.
- Bases: `templates/base_auth.html` (login/cadastro) e `templates/base_painel.html` (cabeçalho `h-14`, menu lateral `<aside id="sidebar">` com as áreas, e JS compartilhado de médico/gestão; cada página define `renderView()` e `initView()`).
  - Menu lateral: no desktop é fixo em altura total e **totalmente retrátil** (`0px`) via botão no cabeçalho ou `Ctrl+B` (estado salvo em `localStorage`, chave `medflow_2027_sidebar_collapsed`); no celular abre como gaveta deslizante (drawer) pelo botão hambúrguer. Ordem dos itens: **Clínica** (Gestão & Recepção, Médico (PEP), Configurações), **Externo** (App Paciente) e rodapé com **Sair da conta** (`/`). O link ativo é destacado por `marcarAbaAtiva()`. A marca MedFlow no cabeçalho leva a `/controle/`. Página nova = view + `pub mod` + rota + link no `<aside>` e cartão em `controle/painel.html`.
  - `paciente/painel.html` **não** estende `base_painel.html` (é página completa): não tem menu lateral nem link de volta.
- "Modo Mobile" dos painéis médico/gestão é um celular **simulado** (moldura `.phone-frame-9-16` alternada por JS), não layout responsivo.
- Os painéis são mockups de frontend (Tailwind/Lucide via CDN); os dados vivem no `localStorage` do navegador, não no backend. As páginas ainda não exigem login.
- `/usuarios/` → `views::usuarios` (POST cadastra o model `Usuario`, que **não** é o usuário de login).
- Nota: o Cot gera migrações por crate, então um segundo `App` com models próprios exigiria outro crate; por isso os "apps" são só módulos.
- `update.py`: script de commit do dono (ruff, `git add .`, mensagem `--tipo: detalhe | data`, push opcional).
