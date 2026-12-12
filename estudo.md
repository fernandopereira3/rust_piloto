# Estudo: o que mudou no projeto_piloto (10 e 11/12/2026)

Diário de estudo do MedFlow, vindo do Django para Rust + Cot. Para cada mudança: **o que foi feito**, **onde está** e **o equivalente no Django**.

---

## 1. Como o projeto está organizado agora

```
src/
  main.rs            ≈ settings (middlewares, apps) + urls.py (fn router)
  models.rs          ≈ models.py (Paciente, Medico)
  migrations.rs      lista das migrações (gerada pelo cot)
  migrations/        ≈ migrations/ do Django (m_0001, m_0002...)
  views.rs           ≈ views/__init__.py: só declara os "apps" (pub mod)
  views/
    auth.rs          → /  (login), /cadastro/, /sair/
    controle.rs      → /controle/ (Configurações) e /controle/medicos/
    gestao.rs        → /gestao/ e /gestao/pacientes/
    medico.rs        → /medico/
    paciente.rs      → /paciente/
templates/
  base_auth.html     ≈ base.html do login/cadastro
  base_painel.html   ≈ base.html dos painéis (cabeçalho, menu lateral, JS compartilhado)
  auth/login.html, auth/cadastro.html
  controle/painel.html, controle/medicos.html
  gestao/painel.html, gestao/pacientes.html
  medico/painel.html, paciente/painel.html
```

### Rotas (`fn router()` em `src/main.rs`)

| URL | View | Faz o quê |
|---|---|---|
| `/` | `views::auth::login_page` (GET) / `login_submit` (POST) | Tela de login. Login certo leva para `/controle/` |
| `/sair/` | `views::auth::sair` | Logout e volta para o login |
| `/cadastro/` 🔒 | `views::auth::cadastro_page` / `cadastro_submit` | Cria usuário de login (só logado, cartão "Criar acesso") |
| `/controle/` 🔒 | `views::controle::painel` | Configurações: cartões das áreas |
| `/controle/medicos/` 🔒 | `views::controle::medicos_page` / `medicos_submit` | Cadastro e lista de médicos (banco) |
| `/gestao/` 🔒 | `views::gestao::painel` | Painel Gestão & Recepção |
| `/gestao/pacientes/` 🔒 | `views::gestao::pacientes_page` / `pacientes_submit` | Cadastro e lista de pacientes (banco) |
| `/medico/` 🔒 | `views::medico::painel` | Painel do Médico (PEP) |
| `/paciente/` | `views::paciente::painel` | App do Paciente (público) |

🔒 = exige login (sem login, redireciona para `/`).

---

## 2. Linha do tempo das mudanças

### 2.1 CLAUDE.md
Arquivo com instruções para o Claude: responder em português, ir com calma, comparar com Django e, por padrão, **você** escreve o Rust com a minha orientação.

### 2.2 Página de login (feita pelo Claude)
- `templates/auth/login.html`: visual do MedFlow (Tailwind, ícones Lucide, tema claro/escuro).
- `src/views/auth.rs`: `LoginForm`, `LoginTemplate`, `login_page` (GET) e `login_submit` (POST).
- O login usa o usuário do próprio Cot (`DatabaseUser`), que é o `User` do `django.contrib.auth`.

```rust
// ≈ user = authenticate(username=..., password=...); login(request, user)
let credenciais = DatabaseUserCredentials::new(dados.username, dados.password);
match auth.authenticate(&credenciais).await? {
    Some(usuario) => {
        auth.login(usuario).await?;
        Redirect::new("/gestao/").into_response()   // ≈ redirect("/gestao/")
    }
    None => tela_login(Some("Usuário ou senha inválidos.".into())),
}
```

> ⚠️ O model `Usuario` (nome, email, idade) **não** é o usuário de login. O de login é o `DatabaseUser` do Cot.

### 2.3 Cadastro (escrito por você, em 5 passos)
1. **Form**: `CadastroForm` com `username`, `password`, `confirm_password`.
2. **Template**: `CadastroTemplate` e a função ajudante `tela_cadastro`.
3. **View GET** `cadastro_page` + rota `/cadastro/`.
4. **View POST** `cadastro_submit`: `DatabaseUser::create_user(...)` (salva a senha com hash).
5. **Validações**: senha com menos de 8 letras, senhas diferentes e usuário repetido.

```rust
// ≈ clean() do Django
if dados.password.as_str().chars().count() < 8 { return tela_cadastro(Some("...".into())); }
if dados.password.as_str() != dados.confirm_password.as_str() { return tela_cadastro(Some("...".into())); }
if DatabaseUser::get_by_username(&db, &dados.username).await?.is_some() { return tela_cadastro(Some("...".into())); }
```

O botão **Criar conta** fica na mesma linha do **Entrar**, na tela de login.

### 2.4 Views separadas em arquivos (feito por você)
O `views.rs` estava crescendo, então o login foi movido para `src/views/auth.rs`, com `pub mod auth;` no topo do `views.rs`. É o mesmo padrão de `migrations.rs` + `migrations/`.

### 2.5 Painel dividido em 3 apps (templates pelo Claude, Rust pelo Claude a seu pedido)
- O antigo `index.html` tinha Médico e Gestão na mesma página, trocados por JavaScript. Ele foi dividido em:
  - `base_painel.html`: cabeçalho, menu com links, tema, toasts e o JS compartilhado (dados no `localStorage`, `showToast`, `addAuditLog`...).
  - `medico/painel.html` e `gestao/painel.html`: cada um com sua parte e seu JS. Cada página define `renderView()` e `initView()`, que a base chama.
- Os dados continuam compartilhados entre as páginas, porque todas leem o mesmo `localStorage`.
- Foram criados `views/gestao.rs`, `views/medico.rs` e `views/paciente.rs` (a view do paciente saiu do `main.rs`).
- Os templates foram para pastas por app (`templates/<app>/`), como no Django.
- `/` passou a ser o login, e o `index.html` antigo foi apagado.

### 2.6 Painel de Controle (template e Rust pelo Claude, a seu pedido)
- `templates/controle/painel.html`: os 3 links do menu (Médico, Gestão, Paciente) viraram cartões grandes. Estende `base_painel.html` e define `renderView()`/`initView()` vazias, porque a base chama as duas.
- Criar uma página nova são sempre os mesmos 3 passos, como no Django:
  1. **View** `src/views/controle.rs` (cópia do `gestao.rs`, trocando o nome da struct e o template) ≈ `def painel(request): return render(request, "controle/painel.html")`.
  2. **Registrar o módulo**: `pub mod controle;` no `views.rs`. No Rust, um arquivo que ninguém declara com `mod` não é compilado.
  3. **URL**: `Route::with_handler_and_name("/controle/", views::controle::painel, "controle")` ≈ `path("controle/", views.painel, name="controle")`.
- O login agora redireciona para `/controle/` em vez de `/gestao/`.
- O menu do cabeçalho saiu do `base_painel.html` (o painel faz esse papel agora). Para voltar ao painel, a marca **MedFlow** no canto do cabeçalho virou um link (`<a href="/controle/">`). A função JS `marcarAbaAtiva()`, que destacava a aba do menu, foi apagada junto.

### 2.7 Menu lateral (feito pelo Claude)
- No `base_painel.html`, o conteúdo agora fica numa linha com duas colunas: `<aside>` (menu) + `<main>` (o `{% block conteudo %}` de cada página).
- Links: Painel de Controle, Médico, Gestão e App Paciente. O da página atual fica destacado pela função JS `marcarAbaAtiva()` (que voltou), comparando o `href` com `location.pathname`.
- É responsivo de verdade (≠ do "Modo Mobile" simulado): `flex-col md:flex-row` = no celular o menu é uma faixa no topo; a partir de 768px (`md:`) vira coluna à esquerda. Os prefixos `sm:`/`md:`/`lg:` do Tailwind são os `@media` do CSS.

### 2.8 Melhoria visual do menu lateral (feito pelo Gemini)
- Refatorado apenas o `templates/base_painel.html` (sem mexer em Rust):
  - **Superfície própria em altura total**: `<aside id="sidebar">` ganhou fundo branco/escuro com borda lateral fixa abaixo do cabeçalho (`h-14` + `md:top-14 md:h-[calc(100vh-3.5rem)]`), separando visualmente a navegação do conteúdo (`max-w-7xl` mantido dentro do `<main>`).
  - **Agrupamento e destaque ativo**: links separados em **Clínica** e **Externo** (App Paciente com seta `arrow-up-right`), cada um com caixa de ícone, subtítulo e indicador lateral azul na página ativa (`marcarAbaAtiva()`).
  - **Totalmente retrátil no desktop**: botão no cabeçalho (ou atalho `Ctrl+B`) oculta a barra suavemente para `0px`, liberando 100% da largura da tela, e salva o estado no `localStorage` (`medflow_2027_sidebar_collapsed`) sem piscar ao trocar de página.
  - **Gaveta deslizante no celular**: em telas pequenas, o menu sai do topo e vira um drawer lateral aberto pelo botão hambúrguer (fecha no `X`, clicando fora ou com `Esc`).
  - **Rodapé da barra**: selo de ambiente seguro e atalho **Sair da conta** apontando para `/` (por enquanto só navega; o logout de sessão no backend fica para o próximo passo).

### 2.9 Renomeação "Painel de Controle" → "Configurações" nos templates (feito pelo Gemini)
- Em `templates/base_painel.html` e `templates/controle/painel.html`, o item e o título passaram para **Configurações** (com ícone `settings` no menu lateral), e a ordem na barra lateral foi trocada para **Gestão & Recepção**, **Médico (PEP)** e **Configurações**.
- A rota `/controle/` e o módulo `src/views/controle.rs` continuam iguais por enquanto (sem mexer no backend Rust).

### 2.10 Dia 11/12/2026: banco de verdade, pacientes, médicos e login obrigatório

- **Limpeza (2026-12-11)**: as 4 views de painel recebiam `StaticFiles` e passavam para o template, que nunca usava (≈ variável de contexto sobrando no `render()`). Agora a struct não tem campos: `struct MedicoTemplate;` (uma *unit struct*, struct vazia, sem `{}`) e a view é `painel()`, sem parâmetros. No Cot, os parâmetros da view são *extractors* (como o `request` do Django, mas você pede só o que precisa). Se não pede, não recebe.

- **Dados de exemplo removidos (2026-12-11)**: `getDefaultSharedState()` (em `base_painel.html` e `paciente/painel.html`) agora começa com listas vazias. O formato de cada item ficou num comentário ali, e esse formato é o rascunho dos futuros models (`Paciente`, `Consulta`, `Receita`, `LogAuditoria`). A chave do `localStorage` mudou para `medflow_2027_state_v2`, para ignorar os dados antigos salvos no navegador. Continuam fixos: listas de CIDs, convênios, médicos e horários (catálogos dos `<select>`) e o médico "logado" na tela do médico.

- **Models `Paciente` e `Medico` (2026-12-11)**: campos opcionais usam `Option<T>` (≈ `null=True, blank=True`); `#[model(unique)]` ≈ `unique=True`; datas com `chrono::NaiveDate` (≈ `DateField`, exigiu `cargo add chrono`). Nomes de campo em `snake_case` (`cpf`, não `CPF`). Senha **nunca** num `String` de model próprio: o login é do `DatabaseUser`, que guarda com hash.
- **Limpeza**: saíram o model `Usuario`, a view `usuarios`, a rota `/usuarios/`, o template `projetoBase_index.html` e o `static/css/main.css`. Ao apagar um campo do model, o compilador aponta todo lugar que ainda o usa (no Django isso só estouraria em tempo de execução).

- **Migrações no Cot 0.8 (2026-12-11)**: `cot migration make` cria e remove tabelas e campos, mas **não altera um campo existente** (ex.: pôr `unique` depois). Nesse caso o comando trava num `todo!()`. Como resolver enquanto a tabela está vazia: `cot migration rollback m_0001_initial --app projeto_piloto` (≈ `migrate app 0001`), apagar o arquivo da migração e a linha dela em `src/migrations.rs`, corrigir o model e rodar `cot migration make` de novo. O atributo `#[model(unique)]` vale para o campo **logo abaixo** dele, como um decorator.

- **Primeira tela com banco: `/gestao/pacientes/` (2026-12-11)**: uma URL com GET (lista, `Paciente::objects().all(db)` ≈ `Paciente.objects.all()`) e POST (`#[derive(Form)] PacienteForm` → `save()` → `Redirect`). Redirecionar depois do POST (padrão POST/Redirect/GET) evita cadastro duplicado no F5. Campo vazio num `Option<...>` do form vira `None`. No template, `{% if let Some(v) = p.cpf %}` mostra um campo opcional e `{% for %}...{% else %}` faz o papel do `{% empty %}` do Django. O Askama escapa HTML sozinho.

- **Cadastro de médicos: `/controle/medicos/` (2026-12-11, escrito pelo Claude a pedido)**: é a mesma receita dos pacientes, em `src/views/controle.rs`: `MedicoForm` → `MedicosTemplate` → `tela_medicos()` → `medicos_page` (GET) e `medicos_submit` (POST). Vale comparar com o `gestao.rs`. Uma diferença: como o `crm` é `String` (obrigatório) e não `Option`, o `query!(Medico, $crm == dados.crm.clone())` compara direto, sem o `is_some()` antes. O campo especialidade usa `<datalist>`, que dá sugestões nativas do navegador mas aceita texto livre.

- **Login obrigatório (2026-12-11)**: o Cot 0.8 não tem `@login_required`. Cada view da clínica recebe `auth: Auth` (≈ `request.user`) e começa com `if !auth.user().is_authenticated() { return Redirect::new("/").into_response(); }`. Por isso o retorno virou `cot::Result<Response>`: a view pode devolver uma página **ou** um redirect. O POST também precisa da checagem, senão dá para cadastrar enviando o formulário direto. `/sair/` chama `auth.logout()` (≈ `logout(request)`). O `/cadastro/` passou a exigir login (antes qualquer um criava conta) e fica no cartão "Criar acesso" das Configurações. Erro comum: esquecer o `use cot::auth::Auth;` (≈ esquecer o `import`), e o compilador avisa `cannot find type Auth`.

- **Barra lateral e Configurações (2026-12-11)**: o item "App Paciente" (seção "Externo") saiu do menu lateral e a tabela de **Logs de Auditoria** saiu da Gestão e foi para o fim de `controle/painel.html` (o cartão "App Paciente" já estava lá). O `renderView()` de cada página é quem desenha a tabela; agora a de Configurações preenche `auditTableBody`. O card "Ambiente Seguro" (só texto) foi trocado por **"Usuário ativo"**.

- **Mostrar o usuário logado em todas as páginas (2026-12-11, escrito por você)**: o Askama **não tem context processor** (≈ `request.user` disponível em todo template no Django): tudo que o template usa precisa ser campo do struct. Solução com menos repetição: uma função em `src/views.rs`, `pub fn usuario(auth: &Auth) -> String` (`&Auth` = empresta sem tomar posse), e cada struct ganha `usuario: String` preenchido com `super::usuario(&auth)` (`super::` ≈ `from .. import`). O `{{ usuario }}` fica uma vez só, no `base_painel.html`. `username()` devolve `Option<Cow<str>>` (anônimo não tem nome): `.unwrap_or_default().to_string()`. Em `tela_medicos` e `tela_pacientes` o `auth` virou 1º parâmetro. **Descartado**: um endpoint `/eu/` com `fetch`, por criar uma rota a mais para proteger. Regra: todo template que estende `base_painel.html` precisa do campo `usuario`, senão o build quebra.
- **Editar paciente, passo 1 (2026-12-12, escrito por você)**: rota `/gestao/pacientes/{id}/` (`{id}` ≈ `<int:pk>`), extrator `Path(id): Path<i64>` (≈ argumento `pk`), `let Some(x) = ... else { return Err(NotFound::new().into()) }` (≈ `get_object_or_404`). Rust não tem argumento opcional: `NotFound::new()` e `NotFound::with_message("...")` são funções diferentes. O nome na rota precisa ser o mesmo da função, e o compilador cobra.
- **Editar paciente, passos 2 a 4 (2026-12-12; template e passo 3 escritos pelo Claude a seu pedido)**: o struct do template é o contexto (≈ `render(..., {...})`); `let Some(mut paciente)` porque variável é imutável por padrão; `save()` num objeto com `id` atualiza (no Cot é `insert_or_update`); `$cpf == x && $id != id` ≈ `.exclude(pk=id)`; link "Editar" na lista.
- **Busca, atalhos e ficha (2026-12-12; HTML do Claude, view da ficha para você escrever)**: busca é um filtro em JavaScript na lista já carregada (com muitos pacientes, trocar por `?q=` no servidor); `/` ou `Ctrl+K` levam à busca; a ficha (≈ `DetailView`) usa `templates/gestao/paciente_ficha.html`.

---

## 3. Conceitos de Rust que apareceram

| Rust | Django/Python | Exemplo no projeto |
|---|---|---|
| `mod auth;` / `pub mod auth;` | um arquivo num pacote. Em Rust **nada entra sem declarar** | `src/views.rs` |
| `a::b::c` | `a.b.c` num import | `views::auth::login_page` |
| `use x::{A, B};` | `from x import A, B` | topo de cada `.rs` |
| `pub` | (tudo é público em Python) | `pub async fn painel` |
| `struct` | classe só com dados | `CadastroForm` |
| `#[derive(Form)]` | `forms.Form` | gera o código que lê o POST |
| `#[derive(Template)]` + `#[template(path=...)]` | `render(request, "x.html", contexto)` | a struct **é** o contexto |
| `Option<T>`: `Some(x)` / `None` | valor ou `None` | `erro: Option<String>` |
| `Result<T>`: `Ok(x)` / `Err(e)` | retorno ou exceção | `cot::Result<Html>` |
| `?` | deixar a exceção subir | `.render()?` |
| `async fn` / `.await` | `async def` / `await` | todas as views |
| `match` | `if/elif` sobre os casos | `match form { FormResult::Ok(d) => ..., ... }` |
| `&valor` | (não existe) emprestar sem entregar (*ownership*) | `get_by_username(&db, &dados.username)` |
| última linha sem `;` | `return` implícito | `tela_cadastro(None)` |
| `"texto".into()` | conversão de tipo | `&str` → `String` |
| `.chars().count()` vs `.len()` | `len()` | `.len()` conta **bytes** ("ç" = 2) |

Extratores: a view **declara** o que precisa nos parâmetros (`db: Database`, `auth: Auth`, `RequestForm(form)`) e o Cot entrega pronto, sem ler o `request` na mão.

Rotas por método: `get(view_get).post(view_post)`. No Django seria `if request.method == "POST"`.

---

## 4. Erros que apareceram e o que significavam

| Erro | Causa | Lição |
|---|---|---|
| `E0061: this function takes 3 arguments but 2 were supplied` | apagou o `, "login"` da rota | `with_handler_and_name(caminho, view, nome)` |
| `expected identifier, found keyword 'if'` | validações coladas **dentro** do `match` | dentro do `match` só vão os casos `Padrão => valor,`. Use `cargo fmt` para ver os blocos |
| `unused import` | `use` sobrando depois de mover código | o compilador lista exatamente o que apagar |
| `field 'static_files' is never read` | o campo existe mas o template não usa | só um aviso, não impede rodar |
| `let` cannot be used for global variables / `expected item, found keyword let` | linhas de código ficaram **depois** do `}` da função | colocar dentro da função |
| `expected Result<Response>, found ()` | `;` no fim da última linha: com `;` a função devolve `()` | tirar o `;` (última expressão sem `;` é o retorno) |
| `cannot find type Auth in this scope` (em `views.rs`) | faltou `use cot::auth::Auth;` nesse arquivo | cada arquivo importa o que usa |
| `Address already in use` | servidor antigo ainda na porta 8000 | **Ctrl+C** encerra; **Ctrl+Z** só pausa (e segura a porta) |

Para matar servidores pausados: `jobs` e `kill %1`, ou `kill -9 <pid>`.

---

## 5. Ambiente

- Rodar: `cargo run` (porta 8000). Testar em outra porta: `cargo run -- -l 8888`.
- Os templates são **compilados para dentro do executável** (Askama), então qualquer mudança em `.html` ou `.rs` pede recompilar e reiniciar. A vantagem é que um erro de template aparece na compilação, e não para o usuário.
- Live reload: o projeto já tem `bacon.toml` e `live_reload.enabled = true`, **mas o bacon do Rust não está instalado**. O `/usr/bin/bacon` da máquina é um programa Ruby com o mesmo nome. Para instalar: `cargo install --locked bacon`, depois `bacon serve`.

---

## 6. Próximos passos sugeridos

1. **Editar médico** (mesmo padrão da edição de paciente).
2. Instalar o bacon do Rust para ter o reload automático.
