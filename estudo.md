# Estudo: o que mudou no projeto_piloto (10/12/2026)

Diário de estudo do MedFlow, vindo do Django para Rust + Cot. Para cada mudança: **o que foi feito**, **onde está** e **o equivalente no Django**.

---

## 1. Como o projeto está organizado agora

```
src/
  main.rs            ≈ settings (middlewares, apps) + urls.py (fn router)
  models.rs          ≈ models.py (Usuario: nome, email, idade)
  views.rs           ≈ views/__init__.py: declara os "apps" + view /usuarios/
  views/
    auth.rs          → /  (login)  e  /cadastro/
    gestao.rs        → /gestao/
    medico.rs        → /medico/
    paciente.rs      → /paciente/
templates/
  base_auth.html     ≈ base.html do login/cadastro
  base_painel.html   ≈ base.html dos painéis (cabeçalho, menu, JS compartilhado)
  auth/login.html, auth/cadastro.html
  gestao/painel.html, medico/painel.html, paciente/painel.html
```

### Rotas (`fn router()` em `src/main.rs`)

| URL | View | Faz o quê |
|---|---|---|
| `/` | `views::auth::login_page` (GET) / `login_submit` (POST) | Tela de login. Login certo leva para `/gestao/` |
| `/cadastro/` | `views::auth::cadastro_page` / `cadastro_submit` | Cria usuário de login |
| `/gestao/` | `views::gestao::painel` | Painel Gestão & Recepção |
| `/medico/` | `views::medico::painel` | Painel do Médico (PEP) |
| `/paciente/` | `views::paciente::painel` | App do Paciente |
| `/usuarios/` | `views::usuarios` | POST que salva o model `Usuario` (antigo) |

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
| `Address already in use` | servidor antigo ainda na porta 8000 | **Ctrl+C** encerra; **Ctrl+Z** só pausa (e segura a porta) |

Para matar servidores pausados: `jobs` e `kill %1`, ou `kill -9 <pid>`.

---

## 5. Ambiente

- Rodar: `cargo run` (porta 8000). Testar em outra porta: `cargo run -- -l 8888`.
- Os templates são **compilados para dentro do executável** (Askama), então qualquer mudança em `.html` ou `.rs` pede recompilar e reiniciar. A vantagem é que um erro de template aparece na compilação, e não para o usuário.
- Live reload: o projeto já tem `bacon.toml` e `live_reload.enabled = true`, **mas o bacon do Rust não está instalado**. O `/usr/bin/bacon` da máquina é um programa Ruby com o mesmo nome. Para instalar: `cargo install --locked bacon`, depois `bacon serve`.

---

## 6. Próximos passos sugeridos

1. **Proteger os painéis** (≈ `@login_required`): hoje `/gestao/`, `/medico/` e `/paciente/` abrem sem login.
2. **Botão Sair** (logout): `auth.logout().await?`.
3. Instalar o bacon do Rust para ter o reload automático.
