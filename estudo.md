# Estudo: o que mudou no projeto_piloto (10 a 23/12/2026)

Diário de estudo do MedFlow, vindo do Django para Rust + Cot. Para cada mudança: **o que foi feito**, **onde está** e **o equivalente no Django**.

---

## 1. Como o projeto está organizado agora

```
src/
  main.rs            ≈ settings (middlewares, apps) + urls.py (fn router)
  models.rs          ≈ models.py (Paciente, Medico, Agendamento, Triagem, Prontuario, Receita, Funcao, Perfil)
  migrations.rs      lista das migrações (gerada pelo cot)
  migrations/        ≈ migrations/ do Django (m_0001, m_0002...)
  views.rs           ≈ views/__init__.py: declara os "apps" (pub mod) + permissões (Usuario, pode, áreas)
  views/
    auth.rs          → /  (login), /cadastro/, /senha/ (trocar minha senha), /sair/
    controle.rs      → /controle/ (Configurações), /controle/medicos/ e /controle/acessos/ (tela "Usuários")
    financeiro.rs    → /financeiro/ (esqueleto, sem models)
    recepcao.rs      → /recepcao/ (Agenda do Dia, chamados, triagem, pacientes, agendamentos, busca, estado-do-dia)
    medico.rs        → /medico/ (PEP, SOAP, receitas, impressão HTML)
    paciente.rs      → /paciente/
data/
  db.sqlite3         banco (fora do git; a pasta vira o volume do Docker)
templates/
  base_auth.html     ≈ base.html do login/cadastro
  base_painel.html   ≈ base.html dos painéis (cabeçalho, menu lateral, JS compartilhado)
  auth/login.html, auth/cadastro.html
  controle/painel.html, controle/medicos.html, controle/acessos.html
  controle/_funcoes.html, controle/_medico.html (includes do Criar acesso e do modal de Usuários)
  recepcao/painel.html, recepcao/chamados.html, recepcao/triagem.html, recepcao/pacientes.html, recepcao/paciente_ficha.html, recepcao/agendamentos.html ...
  recepcao/_status.html, _chamado.html, _campos_agendamento.html, _form_paciente_editar.html (includes)
  medico/painel.html, medico/receita_imprimir.html, paciente/painel.html, financeiro/painel.html
```

### Rotas (`fn router()` em `src/main.rs`)

| URL | View | Faz o quê |
|---|---|---|
| `/` | `views::auth::login_page` (GET) / `login_submit` (POST) | Tela de login. Leva para a 1ª área da pessoa (`Usuario::inicio()`); login sem função não entra |
| `/sair/` | `views::auth::sair` | Logout e volta para o login |
| `/senha/` 🔒 | `views::auth::senha_page` (GET só redireciona) / `senha_submit` (POST) | Trocar a própria senha (modal do cartão do usuário; volta com `?senha=<código>`) |
| `/cadastro/` 🔒 | `views::auth::cadastro_page` / `cadastro_submit` | Criar acesso (só Admin): login, nome, senha, funções e, se Médico, CRM e especialidade |
| `/controle/` 🔒 | `views::controle::painel` | Configurações: cartões das áreas |
| `/controle/medicos/` 🔒 | `views::controle::medicos_page` | Lista do corpo clínico (o médico é criado em Criar acesso) |
| `/controle/acessos/` 🔒 | `views::controle::acessos_page` / `acessos_submit` | Tela **Usuários**: nome, funções, dados de médico e troca de senha (modal Editar) |
| `/financeiro/` 🔒 | `views::financeiro::painel` | Financeiro (Gerente/Admin): só a tela, sem dados ainda |
| `/recepcao/` 🔒 | `views::recepcao::painel` | Recepção: **Agenda do Dia** (banco), atualização automática **sem áudio** e botões de triagem |
| `/recepcao/chamados/` 🔒 | `views::recepcao::chamados` | Chamados do consultório: modo TV com **voz nativa** (`speechSynthesis`), sem barra lateral para quem só tem `Chamados` |
| `/recepcao/estado-do-dia/` 🔒 | `views::recepcao::estado_do_dia` | JSON com o status das consultas de hoje (AGENDA: todas; `CHAMADOS`: só `"Solicitado à Recepção"`; médico: só as dele) |
| `/recepcao/buscar-pacientes/?q=` 🔒 | `views::recepcao::buscar_pacientes` | JSON do autocomplete de paciente (até 10) |
| `/recepcao/pacientes/` 🔒 | `views::recepcao::pacientes_page` / `pacientes_submit` | Lista de pacientes (todos, inclusive para o médico) e cadastro em modal |
| `/recepcao/pacientes/{codigo}/` 🔒 | `views::recepcao::editar_paciente` / `editar_submit` | Salva a edição feita no modal da ficha (a página só aparece com erro) |
| `/recepcao/pacientes/{codigo}/ficha/` 🔒 | `views::recepcao::ficha_paciente` | Ficha com histórico de consultas, triagem, SOAP e receitas |
| `/recepcao/agendamentos/` 🔒 | `views::recepcao::agendamentos_page` / `agendamentos_submit` | Marcar consulta e ver a agenda (banco) |
| `/recepcao/agendamentos/{codigo}/status/` 🔒 | `views::recepcao::mudar_status` (só POST) | Muda o status (bloqueia `"Atendido"` e impede chamar `"Em triagem"`) |
| `/recepcao/agendamentos/{codigo}/triagem/` 🔒 | `views::recepcao::triagem_page` / `triagem_submit` | Triagem opcional (queixa, sinais vitais, alergias, medicações, risco) |
| `/recepcao/agendamentos/{codigo}/` 🔒 | `views::recepcao::editar_agendamento` / `editar_agendamento_submit` | Editar paciente, médico, data/hora e observação (não para "Atendido") |
| `/medico/` 🔒 | `views::medico::painel` | Vai para o PEP do médico ligado ao login (Admin escolhe) |
| `/medico/{codigo}/` 🔒 | `views::medico::pep` | PEP: fila de hoje, triagem, SOAP (com confirmação) e receitas |
| `/medico/prontuario/{codigo}/`, `/medico/receita/{codigo}/` 🔒 | `salvar_prontuario`, `emitir_receita` (POST) | Gravam SOAP e receita; travados depois de "Atendido" |
| `/medico/consulta/{codigo}/receita/` 🔒 | `views::medico::documento_receita` | Receituário HTML A4 para impressão direta (`window.print()`); só o médico, de paciente seu |
| `/paciente/` | `views::paciente::painel` | App do Paciente (público) |

🔒 = exige login **e** uma função que abra a área (ver 2.16); sem ela, redireciona para a 1ª área da pessoa. Nas URLs vai o `codigo` (UUID), nunca o id.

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

### 2.11 Dia 15/12/2026: agendamentos (model seu; views, rota e template pelo Claude, a seu pedido)

Onde está: model `Agendamento` em `src/models.rs`, migração `src/migrations/m_0003_...rs`, views no fim de `src/views/gestao.rs`, rota em `src/main.rs`, tela `templates/gestao/agendamentos.html` e botão "Agendamentos" no topo de `gestao/painel.html`.

- **Model com chave estrangeira**: `pub paciente: ForeignKey<Paciente>` ≈ `models.ForeignKey(Paciente, on_delete=models.PROTECT)`. O `on_delete` padrão do Cot é `Restrict` (≈ `PROTECT`): o banco não deixa apagar paciente ou médico com agendamento. `chrono::NaiveDateTime` ≈ `DateTimeField` sem fuso (≈ `USE_TZ = False`).
- **`#[derive(Debug)]` em `Paciente` e `Medico`**: a migração gerada põe `Debug` no `Agendamento`, e um struct só é `Debug` se todos os campos forem. `Debug` ≈ `__repr__`; o `derive` pede ao compilador para escrever.
- **O form** (`AgendamentoForm`) recebe `paciente: i64` e `medico: i64`: o `<select>` manda só o **id** (o `value` da `<option>`). `data_hora` vem de um `<input type="datetime-local">`, que o Cot já sabe ler para `NaiveDateTime`.
- **Mostrar nomes na lista (≈ `select_related`)**: o `ForeignKey` guarda só o id (`a.paciente.primary_key()`). A tela já carrega todos os pacientes e médicos para os `<select>`, então a view procura o nome nessas listas com duas *closures*:
  ```rust
  let nome_paciente = |id: &Auto<i64>| pacientes.iter().find(|p| &p.id == id).map(|p| p.nome.clone()).unwrap_or_default();
  ```
  `|id| ...` ≈ `lambda id: ...`; `.iter().find(...)` ≈ `next((p for p in pacientes if p.id == id), None)`. O resultado vira uma lista de `LinhaAgenda` (struct só para exibir), ordenada com `sort_by_key(|a| a.data_hora)` ≈ `.order_by("data_hora")`.
- **Validações no POST** (≈ `clean()`):
  1. form inválido (campo vazio) → "Escolha paciente, médico, data e hora.";
  2. paciente/médico inexistente → `let Some(paciente) = query!(...).get(&db).await? else { ... }` mostra o erro na tela em vez de 404 (o id vem do navegador, então não dá para confiar);
  3. **mesmo médico no mesmo horário** → busca os agendamentos daquele `data_hora` no banco e confere o médico em Rust com `.any(...)` (≈ `.filter(...).exists()`).
- **Salvar**: `paciente: paciente.into()`. O `.into()` transforma o `Paciente` buscado em `ForeignKey<Paciente>` (≈ passar o objeto no `Agendamento(paciente=paciente)`).
- **Paciente por texto (pedido seu)**: em vez de `<select>`, um `<input list="lista_pacientes">` + `<datalist>` (autocompletar nativo do navegador, sem biblioteca), com uma `<option>` por paciente: `value` = "Nome — CPF" e os dados em atributos `data-*`. Quando o texto bate com um paciente, um JS curto põe o id num `<input type="hidden" name="paciente">` e mostra telefone, CPF, nascimento, convênio e e-mail. Sem paciente cadastrado, aparece o aviso com link para cadastrar e o `setCustomValidity` bloqueia o envio. O Rust **não mudou**: o servidor continua recebendo só o id (`paciente: i64`). Limite: carrega todos os pacientes na página; com milhares, trocar por uma busca no servidor.
- **Cancelar agendamento (pelo Claude, a seu pedido)**: rota `/gestao/agendamentos/{id}/cancelar/` **só com POST** (`post(...)` no router, por isso o `use cot::router::method::{get, post};`). Um GET ali devolve 405. Motivo: apagar nunca deve ser um link GET, porque navegador, pré-carregamento ou robô podem "visitar" o link sem querer (no Django é a mesma regra da `DeleteView`, que confirma por POST). A view é uma linha: `query!(Agendamento, $id == id).delete(&db).await?` ≈ `Agendamento.objects.filter(pk=id).delete()`; se o id não existir, apaga 0 linhas e só volta para a agenda. Na tabela, cada linha tem um mini `<form method="post">` com o botão **Cancelar** e um `confirm()` do navegador. A mensagem do `confirm` fica num `data-msg` e não escrita dentro do JS: um nome como "D'Ávila" fecharia a string do JavaScript e quebraria o script. A `LinhaAgenda` ganhou o campo `id` para montar a URL. *(Substituído no mesmo dia pelo status, abaixo: a rota `/cancelar/` e a view `cancelar_agendamento` saíram.)*
- **Status do agendamento (pelo Claude, a seu pedido)**: campo `status: String` no model e, em `src/models.rs`, `pub const STATUS: [&str; 5] = ["Agendado", "Confirmado", "Atendido", "Faltou", "Cancelado"]` ≈ `choices=[...]`. Não é um `enum` do Rust porque o Cot 0.8 não sabe guardar enum no banco; então é texto, e a view só aceita o que está em `STATUS` (`STATUS.contains(&dados.status.as_str())`). Agendamento novo nasce `"Agendado"`.
  - **Na tela**: coluna Status com um `<select>` por linha. O `onchange="this.form.requestSubmit()"` envia o form sozinho ao trocar (POST para `/gestao/agendamentos/{id}/status/`). **Cancelar virou um status**: a linha fica apagada e riscada, mas continua na lista (histórico), e dá para desfazer.
  - **`horario_ocupado()`**: a checagem de conflito virou função, usada em dois lugares: ao criar e ao **reativar** um cancelado. Ela ignora os cancelados (o horário fica livre para outro paciente) e, ao reativar, ignora o próprio agendamento (parâmetro `ignorar: Option<&Auto<i64>>`). Se outro paciente pegou o horário depois do cancelamento, a reativação é recusada.
  - **`match` com guarda**: `FormResult::Ok(dados) if STATUS.contains(...) => ...` ≈ um `case` com `if` no Python; `_ => ...` pega todo o resto (form inválido **ou** status fora da lista).
  - **Migração (lição)**: o SQLite não aceita `ALTER TABLE ADD COLUMN ... NOT NULL` sem valor padrão, e o Cot 0.8 não tem `default=` em campo. Como a tabela estava **vazia**, o caminho foi: `cot migration rollback m_0002_auto_20261211_170444 --app projeto_piloto` (≈ `migrate projeto_piloto 0002`, apagou a tabela), apagar a `m_0003` antiga e sua linha em `src/migrations.rs`, `cot migration make` de novo (nova `m_0003_auto_20261215_183807`, já com `status`) e tirar dela o bloco falso do `usuario`. **Com dados na tabela** isso apagaria tudo; aí o campo novo teria que ser `Option<String>` (coluna que aceita NULL).
- **Agenda do Dia em `/gestao/` (pelo Claude, a seu pedido)**: a tabela e os 4 cartões do topo agora vêm do banco, renderizados pelo servidor (antes eram desenhados em JS a partir do `localStorage`; saíram `renderAdminView`, `adminCheckin` e `adminCancel`).
  - **"Hoje" no banco** ≈ `.filter(data_hora__date=hoje)`: `query!(Agendamento, $data_hora >= inicio && $data_hora < fim)`, com `inicio` = hoje 00:00 (`hoje.and_time(NaiveTime::MIN)`) e `fim` = `inicio + Duration::days(1)`. `chrono::Local::now()` usa o fuso do computador.
  - **Cartões**: Consultas hoje (sem cancelados), Confirmadas, Atendidas e Faltas. A contagem é feita na view com uma closure: `let conta = |status: &str| agenda.iter().filter(|a| a.status == status).count();` ≈ `.filter(status=...).count()`. "Taxa de ocupação" e "Faturamento" saíram porque ainda não há dado para eles.
  - **`montar_linhas()`**: a `LinhaAgenda` agora guarda o `Paciente` e o `Medico` inteiros (não só o nome), para a agenda mostrar nascimento, telefone, convênio, especialidade e CRM. A mesma função serve as duas telas (Agenda do Dia e lista de agendamentos). Por isso `Paciente` e `Medico` ganharam `#[derive(Clone)]`: cada linha leva uma **cópia** (`.clone()`), porque em Rust um valor tem um dono só. `filter_map` ≈ `map` + `filter` (pula a linha se o `?` não achar o paciente).
  - **Botões rápidos**: um `<form>` por linha com vários `<button name="status" value="...">`; o navegador manda só o do botão clicado. Agendado → Confirmar; Agendado/Confirmado → Atendido, Faltou, Liberar vaga; Atendido/Faltou/Cancelado → Desfazer (volta para Agendado, passando pela checagem de horário). Todos usam a mesma rota de status.
  - **Voltar para a página certa**: o `StatusForm` ganhou `voltar: Option<String>`; o form da agenda manda `voltar=/gestao/`. A view **só aceita esse valor exato** e, fora isso, volta para `/gestao/agendamentos/`. Aceitar qualquer endereço vindo do navegador seria um *open redirect* (alguém poderia mandar um link que passa pelo MedFlow e cai num site falso). No Django, `url_has_allowed_host_and_scheme` faz esse papel.
  - **Template**: `{% macro kpi(...) %}` ≈ um `{% include %}` com parâmetros. No Askama a macro precisa ficar **fora** dos blocos (topo do arquivo) e cada `{% call kpi(...) %}` fecha com `{% endcall %}`. A cor do status usa `{% match a.status.as_str() %}{% when "Confirmado" %}...{% endmatch %}` ≈ um dicionário status → classe CSS.
  - **Botões da agenda arrumados**: em vez de quatro botões soltos, fica à vista só a **próxima ação** (Agendado → *Confirmar*, Confirmado → *Atendido*) e o resto vai num menu **"⋯"**: Atendido, Faltou, Liberar vaga (ou Desfazer), e Editar. O menu é o atributo `popover` do HTML (nativo, sem biblioteca): `<button popovertarget="acoes-3">` abre `<div id="acoes-3" popover>`, que fecha sozinho ao clicar fora ou apertar Esc. Ele abre numa camada acima da página, então a tabela (que tem rolagem lateral) não o corta; um JS de ~6 linhas só o posiciona abaixo do botão e o fecha ao rolar a página.
  - **Continua mockup**: o cartão "Lista de Espera WhatsApp" ainda grava no `localStorage` e não aparece na agenda do banco.
- **Editar agendamento (pelo Claude, a seu pedido)**: `/gestao/agendamentos/{id}/` com GET (formulário preenchido) e POST (salva), no mesmo padrão do "editar paciente". Link "Editar" na lista de agendamentos e no menu "⋯" da Agenda do Dia.
  - **`{% include %}` para não duplicar o formulário**: os campos (paciente por texto + `<datalist>`, médico, data/hora, observação, cartão com os dados do paciente e o JS da busca) foram para `templates/gestao/_campos_agendamento.html`, usado pela tela de agendar e pela de editar (≈ `{% include %}` do Django). O include enxerga as variáveis da página que o inclui, por isso as duas structs têm `pacientes`, `medicos` e **`editando: Option<LinhaAgenda>`**: `None` na tela de agendar (campos vazios) e `Some(...)` na edição (campos com `value="..."`). O `<input type="datetime-local">` precisa do formato `%Y-%m-%dT%H:%M`.
  - **Mesmas validações do cadastro** + o conflito de horário ignora o próprio agendamento (`horario_ocupado(..., Some(&agendamento.id))`). Um cancelado não ocupa horário, então pode ser movido livremente. O status **não** muda na edição (continua nos botões da agenda/lista).
  - **Voltar para onde veio**: a função `destino()` (usada pela troca de status e pela edição) só aceita `"/gestao/"`; qualquer outro valor volta para `/gestao/agendamentos/`. Na edição, o JS olha o `document.referrer` (≈ `request.META["HTTP_REFERER"]`): se veio de `/gestao/`, preenche o campo escondido `voltar` e os links "Voltar"/"Cancelar". Limite: se o salvar der erro e você corrigir, volta para a lista.
  - `montar_linhas(vec![agendamento], ...).pop()` reaproveita a mesma função da agenda para uma linha só (`.pop()` tira o último item do `Vec` ≈ `list.pop()`, devolvendo `Option`).
- **Duração da consulta (pelo Claude, a seu pedido)**: campo `duracao: Option<i32>` (minutos) no `Agendamento`, migração `m_0004_...` (≈ `AddField`; o bloco falso do `usuario` foi apagado, como sempre).
  - **Por que `Option`**: a tabela já tinha agendamento, e o SQLite não deixa criar coluna obrigatória sem valor padrão (o Cot 0.8 não tem `default=`). Então a coluna aceita NULL, e `None` vale `DURACAO_PADRAO` (30 min). Agendamento novo ou editado sempre grava `Some(minutos)`.
  - **Métodos no model** ≈ `def fim(self)` no Django: `impl Agendamento { pub fn minutos(&self) -> i32 {...} pub fn fim(&self) -> NaiveDateTime {...} }`. Em Rust os dados ficam na `struct` e os métodos num bloco `impl` separado; `&self` ≈ `self`. `fim()` = `data_hora + Duration::minutes(...)`.
  - **Formulário**: `<select name="duracao">` com 15, 20, 30, 40, 45, 60, 90 e 120 min (novo começa em 30; editando, vem a duração salva), no `_campos_agendamento.html`. A grade passou de 4 para 5 colunas. No Askama dá para iterar uma lista escrita no próprio template: `{% for m in [15, 20, 30] %}` (o `m` vem como referência, por isso `*m`). A view aceita de 5 a 480 min: `(5..=480).contains(&dados.duracao)` ≈ `5 <= duracao <= 480` (`..=` inclui o 480).
  - **Conflito agora é sobreposição**, não só "mesmo horário": `horario_ocupado()` recebe início e duração e recusa se `a.data_hora < fim && inicio < a.fim()` (cada consulta começa antes da outra terminar). Encostar pode: 09:00–10:00 e 10:00–10:30 convivem. Busca no banco só os agendamentos de 1 dia antes a 1 dia depois e confere médico, status e sobreposição em Rust.
  - **Na tela**: Agenda do Dia mostra `09:00–10:00` e a duração; a lista mostra `22/12/2026 09:00–10:00 (60 min)`.
- **Testado** numa cópia do banco (porta 8888): criar, conflito de horário, campo vazio, paciente inexistente, ordem da lista e redirect sem login. O seu `db.sqlite3` só ganhou a tabela vazia.
- **Ficou de fora** (próximos passos): a lista de espera de verdade.

### 2.12 Dia 16/12/2026: código aleatório no lugar do id na URL (passo 1 escrito por você)

- **Problema**: `/gestao/pacientes/1/`, `/2/`… deixa qualquer um adivinhar os próximos e contar os pacientes. O login continua sendo a fechadura; o código aleatório é uma camada a mais (≈ `UUIDField(default=uuid.uuid4)` no Django). Hashids/sqids **não** servem para isso, porque dá para decodificar.
- **Passo 1 (Paciente)**: `uuid = { version = "1", features = ["v4"] }` no `Cargo.toml`, `pub codigo: String` no model e `codigo: uuid::Uuid::new_v4().to_string()` no `pacientes_submit`. O `id` inteiro continua existindo, porque é ele que o `ForeignKey` usa.
- **Migração `m_0005`**: sem `#[model(unique)]`, porque o SQLite recusa `ADD COLUMN ... UNIQUE` até em tabela vazia (um UUID v4 praticamente não se repete). Como o campo é `NOT NULL`, o paciente e o agendamento de teste foram apagados antes (backup em `/tmp/claude-1000/s/868443008048/scratchpad/db.sqlite3.bak`). Um segundo `make` criou a `m_0006`, só com o bloco falso do `usuario`, que foi apagada.
- **Passos 2 a 4 (pelo Claude, a seu pedido)**: `Medico` e `Agendamento` também ganharam `codigo` (migração `m_0006`). O médico de teste foi guardado, a tabela esvaziada para a migração e ele foi devolvido com o mesmo id e um código novo. Agora **nenhum id inteiro aparece** em URL ou formulário:
  - Rotas `/gestao/pacientes/{codigo}/`, `/gestao/agendamentos/{codigo}/` e `/{codigo}/status/`: `Path(codigo): Path<String>` + `query!(X, $codigo == codigo)` ≈ `get_object_or_404(X, codigo=codigo)`. O id antigo (`/gestao/pacientes/2/`) agora dá 404.
  - `AgendamentoForm`: `paciente` e `medico` viraram `String` (o código); o `<select>` e o campo escondido mandam `{{ m.codigo }}` / `{{ p.codigo }}`.
  - CPF repetido ao editar: antes era `$id != id` na consulta; agora busca quem tem o CPF e compara em Rust: `.is_some_and(|o| o.id != paciente.id)` ≈ `.exclude(pk=paciente.pk).exists()`.
  - **Erro novo (move parcial)**: em `LinhaAgenda { codigo: a.codigo, fim: a.fim(), ... }`, o `a.codigo` (uma `String`) é **movido** para fora de `a`, e depois `a.fim()` não pode mais usar `a` emprestado. Solução: pôr `codigo: a.codigo` por último. Os campos do `{ }` são avaliados na ordem escrita.
  - **Testado** numa cópia do projeto (porta 8888): editar, agendar, mudar status, cadastrar médico, CPF repetido, id inteiro dando 404 e redirect sem login.

- **Ficha do paciente (pelo Claude, a seu pedido)**: o template `paciente_ficha.html` já existia, mas sem view e sem rota (o link do nome dava 404). Agora existem a rota `/gestao/pacientes/{codigo}/ficha/` e a view `ficha_paciente` (≈ `DetailView`), e a ficha mostra também o **histórico de consultas**, da mais recente para a mais antiga.
  - **Filtrar por ForeignKey**: `query!(Agendamento, $paciente == paciente.id)` **não compila**, porque o campo é `ForeignKey<Paciente>` e não `i64`. O erro do compilador lista o que é aceito: `&T`, o próprio objeto. Fica `query!(Agendamento, $paciente == &paciente)`, igualzinho ao Django `Agendamento.objects.filter(paciente=paciente)`.
  - Reaproveita `montar_linhas()`, passando só esse paciente: `std::slice::from_ref(&paciente)` transforma um item numa lista de 1 sem copiar. `consultas.reverse()` ≈ `.order_by("-data_hora")`.
- **Duração saiu da tela (pedido seu, vai voltar de outro jeito)**: tirei o `<select>` "Duração" do formulário e o "09:00–09:30 (30 min)" das listas, da Agenda do Dia e da ficha (agora só aparece o início). No Rust, o campo saiu do `AgendamentoForm` e da `LinhaAgenda`. Agendamento novo grava `duracao: None` (= 30 min), e a edição mantém a duração que o agendamento já tinha. A **coluna no banco ficou**, porque apagá-la exigiria migração; o `horario_ocupado()` continua barrando sobreposição usando 30 min.

### 2.13 Dia 16/12/2026: fluxo de chamada pela recepção (vindo do HTML novo do front)

- **De onde veio**: o front mandou `medflow_2027_app_mobile_ecossistema_cl_nico.html`. A novidade no desktop: o médico **solicita** o próximo paciente, a recepção recebe um alerta e **encaminha**.
- **Passo 1 (escrito por você)**: `STATUS` passou de 5 para 9 valores, na ordem do fluxo: Agendado → Confirmado → Aguardando → *(Check-in)* Na recepção → *(médico solicita)* Solicitado à Recepção → *(Encaminhar)* Em Atendimento → Atendido, mais Faltou e Cancelado.
  - **Array tem tamanho no tipo**: `[&str; 5]` e `[&str; 9]` são tipos diferentes, então o `status_opcoes: [&'static str; 9]` do template também precisou mudar. Em Python, `choices` é uma lista que cresce à vontade.
  - **Sem migração**: o status é `String` e o `STATUS` é só uma constante; o banco não muda (no Django, mexer em `choices` gera migração mesmo assim).
- **Passo 2 (template pelo Claude)**: em `gestao/painel.html`, cores para os status novos; o botão à vista segue o fluxo (Confirmar → Check-in → Encaminhar → Atendido); no menu "⋯" entrou "Voltar p/ recepção" para chamado por engano. No topo, um alerta amarelo para cada "Solicitado à Recepção", feito com `{% for %}` + `{% if %}` em cima da mesma `agenda` (sem mudar a view).
- **Passo 3 (PEP usando o banco)**:
  - **3a (você)**: `/medico/` = escolher o médico; `/medico/{codigo}/` = view `pep` com a fila de hoje desse médico (`montar_linhas` reaproveitada da gestão). `pub` na `LinhaAgenda`, nos campos e na `montar_linhas`: em Rust **cada item** é privado ao seu módulo até ganhar `pub` (erro `E0603`). `#[derive(Clone)]` para o `.cloned()` do paciente atual. `fila.iter().find(...)` ≈ `next((a for a in fila if ...), None)`.
  - **Pegadinha do `query!`**: `$medico == &medico && ...` dá `expected an expression`; guardar antes `let do_medico = &medico;` resolve.
  - **3b (você)**: `destino()` aceita `voltar` que comece com `/medico/` (≈ `url_has_allowed_host_and_scheme`, contra *open redirect*). `match` com guarda (`Some(v) if ... => v`). Saiu o `'static` do retorno, porque agora ele pode devolver um empréstimo da entrada.
  - **3c (Claude, template)**: fila, paciente atual, "Solicitar Próximo" e "Finalizar Consulta" vêm do servidor e postam no `mudar_status` com `voltar=/medico/{codigo}/`. O selo de status virou include (`gestao/_status.html`), usado pela Agenda do Dia e pelo PEP. SOAP e receita continuam mockup, mas sem `localStorage`. Testado numa cópia (porta 8888): solicitar → alerta na recepção → encaminhar → finalizar, e `voltar=https://evil.com/` é recusado.
- **Passo 4 (SOAP no banco)**:
  - **4a (você)**: model `Prontuario` (`ForeignKey<Agendamento>`, S/O/A/P e CID como `String`, `atualizado_em`), migração `m_0007` (com o bloco falso do `usuario` apagado). Um prontuário por **consulta**; o histórico do paciente vem pelas consultas dele.
  - **4b (você)**: `POST /medico/prontuario/{codigo}/` (`salvar_prontuario`) ≈ `update_or_create` feito com `match Some(p) => p, None => Prontuario {...}`; o `save()` decide sozinho entre INSERT e UPDATE. `*agendamento.medico.primary_key()` antes do `agendamento.into()`, porque o `.into()` **consome** a variável. `Ok(query!(...).await?)`: o `?` converte o erro do banco em `cot::Error`.
  - **4c (Claude, template)**: o cartão SOAP virou `<form method="post">` com `name=` nos campos e os valores salvos preenchidos ("salvo às HH:MM"). O Askama escapa o HTML digitado (`<b>` vira texto). Testado numa cópia: salvar, recarregar e ver os dados.
- **Passo 5 (receita no banco)**:
  - **5a (você)**: model `Receita` (`ForeignKey<Agendamento>`, `medicamento`, `posologia`, `emitida_em`), migração `m_0008`. **Várias por consulta** e sem edição: se errou, emite outra.
  - **5b (Claude, a seu pedido)**: `POST /medico/receita/{codigo}/` (`emitir_receita`) sempre cria. `ReceitaForm` com `String` = obrigatório (≈ `blank=False`). `receitas_da_consulta` usa `.all()` (≈ `list(qs)`) em vez de `.get()` (≈ `.first()`) e ordena com `std::cmp::Reverse` (≈ `order_by("-emitida_em")`).
  - **5c (Claude)**: medicamento e posologia viraram **texto livre** escrito pelo médico (antes era um `<select>` fixo), com `required`. Abaixo do form, a lista "Emitidas nesta consulta". Depois, a pedido seu, o botão virou "Gravar Receita" e saiu a menção a ICP-Brasil: a ideia é gerar um PDF com a posologia.
- **Passo 6 (documento da receita, pelo Claude a seu pedido)**: no padrão do SisUni, **sem PDF**. `documentos/timbrado.docx` tem só cabeçalho e rodapé; `src/documentos.rs` (≈ `Funcoes/documentos.py`) copia o timbrado trocando o corpo e devolve o .docx com `content-disposition: inline` (≈ `send_file(..., as_attachment=False)`).
  - Um `.docx` é um **zip** de XMLs: crate `zip` (≈ `pip install`, via `cargo add zip --no-default-features --features deflate`). Só o `word/document.xml` é reescrito; cabeçalho, rodapé e logos são copiados com `raw_copy_file`.
  - `#[cfg(test)] mod testes` + `cargo test` ≈ `tests.py` + `manage.py test`. `Box<dyn Error>` ≈ `except Exception`; `.map_err(cot::Error::internal)` vira erro 500.
  - Pegadinhas: no `zip` 9, `name()` devolve `Result` (`name()?`); nome de arquivo com acento no `content-disposition` faz o cabeçalho ser descartado sem aviso (ficou só a data no nome).
- **Vários remédios no mesmo documento (pelo Claude, a seu pedido)**: o documento passou a ser **por consulta** (`/medico/consulta/{codigo}/receita/`) e lista todas as receitas dela, numeradas ("1. Losartana…" + posologia embaixo). Cada "Gravar Receita" adiciona um remédio; o botão "Documento da receita" fica acima da lista. Sem mudar o model: ele já permitia várias receitas por consulta. `for (i, r) in receitas.iter().enumerate()` ≈ `for i, r in enumerate(receitas)`; `vec![...]` + `push`/`extend` ≈ `list.append`/`list.extend`.
- **Dados de teste**: 1.728 agendamentos (dez/2026 e jan/2027) criados direto no banco pelo Claude; hoje (16/12) tem exemplos de cada status novo.
### 2.14 Dia 16/12/2026: prescrição em modal (template pelo Claude)
- O form fixo virou um botão **"Nova receita"** que abre um `<dialog>` nativo (`showModal()`, sem biblioteca), onde o médico adiciona/remove quantas linhas medicamento + posologia quiser (`<template>` clonado pelo JS).
- Nenhuma mudança no Rust: ao gravar, o JS faz um `fetch` POST por linha, em sequência, na mesma rota `/medico/receita/{codigo}/` (≈ enviar o mesmo form N vezes). Se uma falhar, as já gravadas saem do modal e só o resto é reenviado.
- Alternativa "mais Django" para depois: um POST só com listas (≈ formset). Precisaria mexer no Rust (ler campos repetidos), por isso por ora ficou no JS.
- Bug do modal da receita: o `fetch` com `body: new URLSearchParams(...)` manda `Content-Type: application/x-www-form-urlencoded;charset=UTF-8` e o `RequestForm` do Cot 0.8 recusa com **400** por causa do `;charset`. Correção: mandar o cabeçalho explícito sem charset e `body: dados.toString()`. O `<form>` normal do navegador não tem esse problema (não põe charset).
- PEP: o "Finalizar Consulta" só aparecia em "Em Atendimento"; se a recepção não clicasse em "Encaminhar", o médico ficava sem botão (paciente em "Solicitado à Recepção"). Agora aparece nos dois status.

### 2.15 Dia 16/12/2026: SOAP e receitas na ficha do paciente (passo 7: Rust seu, template pelo Claude)
- `prontuario_da_consulta`/`receitas_da_consulta` viraram `pub` e a gestão importa com `use super::medico::{...}` (≈ `from .medico import ...`).
- `ConsultaFicha { linha, prontuario: Option<Prontuario>, receitas }`: uma consulta do histórico com o que o médico registrou (≈ `prefetch_related` feito na mão).
- `for linha in consultas { ... .await? ... }`: `for` em vez de `.map()` porque dentro do `.map()` não dá para usar `.await`; o `for` **move** cada linha para dentro da struct.
- Template: `{% let a = &c.linha %}` para não reescrever a tabela; um `<tr>` extra com SOAP e receitas só quando houver (`c.prontuario.is_some() || !c.receitas.is_empty()`).
- Erro que apareceu: o campo antigo `consultas: Vec<LinhaAgenda>` ficou junto com o novo → E0124 "field already declared" (≈ dois atributos com o mesmo nome numa classe, só que o Rust recusa).
- Banco de teste populado (2026-12-16, script Python direto no SQLite, fora do projeto): histórico de out–nov/2026 (≈80% Atendido, 10% Faltou, 10% Cancelado) e SOAP + receitas por especialidade em todo "Atendido". Backup do banco anterior no scratchpad do Claude (temporário).


### 2.16 Dia 18/12/2026: permissões por função (feito pelo Claude, a pedido)
- Regra combinada: **Recepcionista** (≈ enfermeira) vê todos os pacientes, SOAP e documentos, cadastra e edita o cadastro; **Médico** só o próprio PEP, vê tudo dos pacientes "seus" (agendamento não cancelado com ele, ≈ `ManyToMany(through=Agendamento)`), reimprime de qualquer médico nesses pacientes e só escreve nas consultas dele; **Gerente** só agenda; **Admin** só Configurações (depois mudou: Admin vê tudo, ver 2.18; médico vê todos os pacientes, ver 2.23; receita só o médico, ver 2.20). Uma pessoa pode ter várias funções.
- `Funcao { usuario, nome }`: uma linha por função (≈ tabela intermediária do `user.groups`; o Cot 0.8 não tem `ManyToManyField` nem grupos no `DatabaseUser`).
- `Medico.usuario: Option<String>` (≈ `OneToOneField(User)`): `Option` porque a tabela já tinha linhas.
- Áreas como constantes em `src/views.rs` (`AGENDA`, `PACIENTES`, `RECEPCAO`, `PEP`, `CONFIGURACOES`) e `u.pode(AREA)` ≈ `@user_passes_test`. Permissão por registro (`e_medico_da_consulta`, `atende`; o `ve_paciente` saiu em 2.23) ≈ `has_object_permission` do DRF.
- `struct Usuario` com `impl Display`: o template continua com `{{ usuario }}` e ainda chama `usuario.ve_agenda()` (≈ `{% if perms.x %}`).
- Tela nova `/controle/acessos/` para dar funções a logins que já existiam; `/cadastro/` também escolhe as funções. Login sem função não entra.
- Migração m_0009: apagado o `remove_model(..."projeto_piloto__usuario")` falso, como sempre.
- Banco: `fernando` ganhou Admin + Gerente + Recepcionista direto no SQLite; `gustavo` ficou sem função (não entra até receber uma em Acessos).
- Banco de teste (18/12, script Python direto no SQLite): login `recepcao` (Recepcionista) e um login por médico, `nome.sobrenome` sem acento e sem Dr/Dra (ex.: `carla.gomes`), já ligado ao `Medico`. Senha de todos: `medflow123` (só desenvolvimento).

- Médico e login viraram **um cadastro só** (decisão: todo médico que atende tem login, pensando no financeiro). Em Criar acesso, o checkbox "Médico" abre os dados do médico; a view valida (≈ `ProfileForm.is_valid()` + `clean_crm`) **antes** de criar o login e grava os dois ligados. `/controle/medicos/` ficou só como lista; saíram `MedicoForm` e `medicos_submit`. Em Acessos a função Médico existe enquanto houver um `Medico` ligado ao login (depois o modal de Acessos passou a marcar/desmarcar, ver 2.17).

- **Banco zerado (18/12)**: `db.sqlite3` apagado e recriado pelas migrações (o servidor aplica ao subir). Só ficou o login `fernando` (mesma senha de antes, o hash foi copiado) com Admin + Gerente + Recepcionista. Os logins de teste (`recepcao`, médicos) e todos os pacientes/agendamentos sumiram. Para criar a equipe: Configurações → Criar acesso.

### 2.17 Nome da pessoa ≠ login (model `Perfil`)

- O `DatabaseUser` do Cot só tem `username` e senha (no Django o `User` tem `first_name`). Para guardar o nome criamos `Perfil { usuario, nome }`, o equivalente ao `Profile` com `OneToOneField(User)`.
- Criar acesso pede para todos: **usuário (login)**, **nome** e senha. Se "Médico" estiver marcado, pede também CRM e especialidade (os telefones saíram).
- Em Acessos, a coluna "Médico ligado" virou **Nome** (vem do `Perfil`). Logins criados antes disso aparecem com "—".
- O modal de Acessos edita também o **nome**. No Django isso seria `Profile.objects.update_or_create(...)`; aqui é `query!(Perfil, $usuario == login).get()` com `.unwrap_or(Perfil { ... })` e depois `.save()`. O `save` faz UPDATE quando o `id` já existe e INSERT quando é `Auto::auto()`. Se o login for de um médico, o `Medico.nome` muda junto.
- O rodapé do menu lateral mostra o nome do `Perfil` em vez do login. O `Usuario` ganhou o campo `pessoa: Option<String>`, e o `Display` usa `pessoa.as_deref().unwrap_or(&nome)` (≈ `get_full_name() or username`). O `nome` continua sendo o login, porque é ele que as checagens comparam.
- Em Acessos, a função **Médico** agora aparece no modal, com CRM e especialidade (include `controle/_medico.html`, o mesmo do Criar acesso). Na view, um `match (atual, do_crm)` decide o que fazer, como um `if/elif` sobre duas variáveis ao mesmo tempo: atualizar o médico, criar um novo, religar um médico antigo pelo CRM ou recusar um CRM repetido. Desmarcar não apaga o `Medico` (as consultas apontam para ele, como um `on_delete=PROTECT`); só limpa o `usuario`.

### 2.18 Admin vê tudo (≈ `is_superuser`)

- `Usuario::pode()` agora começa com `self.admin() || ...`: quem tem a função Admin passa por todas as áreas, como o `is_superuser` do Django, que passa por todo `has_perm`.
- No PEP, o Admin sem médico ligado escolhe o médico em `/medico/`. Em `/medico/{codigo}/`, um `match` com guarda (`None if u.admin() => ...`) busca qualquer médico pelo código.
- SOAP, receita e status continuam só com o médico da consulta: o Admin vê, mas não escreve no prontuário de outro médico.

### 2.19 Idade no lugar da data de nascimento

- O `impl Paciente { fn idade(&self) -> Option<String> }` em `models.rs` funciona como um método no model do Django (`def idade(self)`). O template chama `{% if let Some(i) = p.idade() %}{{ i }}{% endif %}`.
- O `self.nascimento?` dentro de uma função que devolve `Option` sai cedo com `None` quando não há data, como um `if not self.nascimento: return None`.
- A conta fica em `idade_em(nascimento, hoje)`, separada para poder testar com datas fixas (`cargo test calcula_idade`). Caso difícil: de 31/jan a 1º/mar dá "1 mês e 1 dia", porque fevereiro é mais curto.
- A data continua no banco e nos formulários de cadastro e edição. Só a exibição mudou: lista de pacientes, ficha, agenda do dia e fila do PEP.

### 2.20 Dia 18/12/2026: marca da clínica e banco zerado de novo

- A marca virou só o logo + "MedFlow" (na cor da marca), no painel e no login/cadastro. Saíram o "2027", o selo "RBAC Ativo" e "Tempo Real • LGPD & CFM".
- O banco foi zerado de novo: ficou só o login `fernando` (Admin, Gerente, Recepcionista e o nome no `Perfil`). Para criar a equipe: Configurações → Criar acesso.
- Os `.md` chegaram a ir para uma pasta `claudio/`, mas voltaram para a raiz: o Claude Code só lê sozinho o `CLAUDE.md` da raiz do projeto.
- **Botão "Imprimir receita"**: antes o botão só aparecia enquanto o paciente estava no consultório. Depois de "Finalizar", ele sumia do PEP, e na ficha era só um link pequeno "Documento". Agora a Fila do Dia mostra o botão em toda consulta com receita: a view monta `com_receita: Vec<String>` e o template testa `com_receita.contains(a.codigo)`, como um `{% if a.codigo in com_receita %}`. Na ficha, o link virou o mesmo botão verde.
- **Só o médico imprime ou reimprime receita** (regra do dono). Recepção e Admin não podem mais, mesmo com o "Admin vê tudo". Por isso `documento_receita` não usa `pode()` (que deixa o Admin passar): exige `medico_logado` + `atende`. No template, o botão fica dentro de `{% if usuario.e_medico() %}`, ≈ `{% if "Médico" in user.groups %}`.

### 2.21 Busca de paciente por autocomplete (igual ao sistemasg_white)

- Antes, o servidor mandava **todos** os pacientes num `<datalist>`. Agora o JS pergunta ao servidor enquanto a pessoa digita: `GET /gestao/buscar-pacientes/?q=mar` devolve até 10 pacientes em JSON.
- Django × Cot:
  - `request.GET.get("q")` → extrator `UrlQuery(params): UrlQuery<HashMap<String, String>>`
  - `nome__icontains=q` → `$nome.icontains(q)` dentro do `query!`
  - `Q(...) | Q(...)` → `||`
  - `[:10]` → `.limit(10)`
  - `JsonResponse(...)` → `Json(...)`
- Sem `#[derive(Serialize)]`: o `BTreeMap` (≈ dict) já sabe virar JSON, então não foi preciso adicionar o crate serde.
- `query!(...)` devolve um valor temporário: `.limit(10).all(&db)` tem que vir **na mesma expressão**. Guardar numa variável e chamar `.limit` depois dá o erro E0716 (*temporary value dropped while borrowed*).
- A lista é montada com `textContent`, nunca com `innerHTML`: um paciente chamado `<img onerror=...>` aparece como texto e não executa nada. É o problema que o sistemasg_white tem.
- Limites: o CPF só é achado digitado inteiro (o `icontains` do Cot 0.8 não aceita campo `Option<String>`). O `LIKE` do SQLite só ignora maiúscula/minúscula em letras sem acento: "otávio" acha "Otávio", mas "OTÁVIO" não, e "otavio" (sem acento) também não.

---

### 2.22 Banco populado para teste e cadastro de paciente em modal (18/12/2026)

- Banco populado por script Python direto no SQLite (≈ `loaddata`): 3 médicos com login (`ana.souza`, `bruno.lima`, `carla.gomes`, senha `medflow123`) e 20 pacientes. Os atendimentos de teste foram criados e depois apagados a pedido (agendamentos, SOAPs e receitas zerados).
- Em `/gestao/pacientes/` o formulário de cadastro saiu da página e virou um modal (`<dialog>` nativo, `showModal()`), aberto pelo botão "Novo paciente". Só HTML: o `<form>` continua postando no mesmo `/gestao/pacientes/`, então o Rust não mudou. Se der erro (ex.: CPF repetido), a página volta com a mensagem em cima e o modal fechado.
- Link "← Voltar" passou para a ponta esquerda, na mesma linha do título (antes ficava solto à direita), em todas as telas que têm: pacientes, ficha, editar paciente, agendamentos, editar agendamento, acessos e médicos. À direita fica só a ação da tela (ex.: "Novo paciente").
- Editar paciente também virou modal, na ficha (botão "Editar"). O form foi para um include, `gestao/_form_paciente_editar.html` (≈ `{% include %}` do Django), usado pelo modal e pela página `paciente_editar.html`, que agora só aparece quando o POST dá erro (ex.: CPF repetido). No Rust, `editar_submit` passou a redirecionar para a ficha (`Redirect::new(format!(".../{}/ficha/", paciente.codigo))`, ≈ `redirect("ficha", codigo=...)`) em vez da lista.

### 2.23 Médico vê todos os pacientes (18/12/2026)

- Regra nova do dono: o médico vê **todos** os pacientes e o histórico deles (SOAP e receitas de qualquer médico). Antes via só os "seus" (com agendamento), e por isso a lista ficou vazia quando os atendimentos foram apagados.
- No Rust: `tela_pacientes` perdeu o filtro do médico (≈ tirar o `.filter(agendamento__medico=...)`), e a função `ve_paciente` foi apagada, porque a checagem `u.pode(PACIENTES)` da `ficha_paciente` já basta.
- O que não mudou: o médico só escreve nas consultas dele, e só reimprime receita de paciente seu (`atende`). A ficha recebe `pode_imprimir: bool` para esconder o botão "Imprimir receita" dos outros (≈ mandar uma variável no `context` em vez de testar no template).

### 2.24 Avisos em tempo real e som de volta (18/12/2026)

- Problema: depois que a agenda passou a vir do servidor, o check-in e o "Solicitar Próximo" só apareciam para a outra pessoa depois de atualizar a página, e o som (que existia no mockup com `localStorage`) tinha sumido.
- Solução (≈ polling com `JsonResponse` no Django): rota `GET /gestao/estado-do-dia/` (`estado_do_dia` em `src/views/gestao.rs`) devolve o status das consultas de hoje. O JS (`vigiarAgenda` no `base_painel.html`) pergunta a cada 5 s; se mudou, toca o som, mostra um aviso e redesenha só o conteúdo da página, sem recarregar.
- Por que não recarregar a página: o navegador só deixa tocar som depois de um clique na página, e um reload perde essa liberação. Por isso a página é buscada com `fetch` e só o `<div id="conteudo">` é trocado.
- Se o médico está escrevendo o SOAP, a tela não é redesenhada (perderia o texto): só toca o som e mostra o aviso; a tela atualiza depois de salvar.
- Limite: é polling (uma pergunta a cada 5 s por tela aberta). Para muitos usuários, o caminho é SSE/WebSocket (≈ Django Channels).

### 2.25 "Gestão & Recepção" virou "Recepção" (18/12/2026)

- Só o texto nas telas (menu lateral, título da página, cartão em Configurações, "Voltar para Recepção"). A rota `/gestao/`, o módulo `src/views/gestao.rs` e a pasta `templates/gestao/` continuam com o nome antigo (≈ trocar o `verbose_name` sem renomear o app no Django).
- Depois a rota também mudou: todas as URLs `/gestao/...` viraram `/recepcao/...` (Agenda do Dia, pacientes, agendamentos, busca e estado-do-dia) em `src/main.rs`, nos `Redirect`, no `destino()` e nos templates. É como mudar o `path("gestao/", ...)` no `urls.py`: sem `{% url %}` aqui, cada link escrito à mão teve que ser trocado. `/gestao/` antigo agora dá 404.
- Por fim, tudo que era "gestão" virou "recepção": `git mv src/views/gestao.rs src/views/recepcao.rs` e `git mv templates/gestao templates/recepcao` (≈ renomear o app no Django), mais `pub mod recepcao;` em `src/views.rs`, `views::recepcao::...` no `main.rs`, `use super::recepcao::...` no `medico.rs`, os `#[template(path = "recepcao/...")]`, os `{% include "recepcao/..." %}` e `GestaoTemplate` → `RecepcaoTemplate`. Nas seções antigas deste diário os nomes `gestao` ficaram como eram na época.

### 2.26 PEP primeiro (18/12/2026)

- Quem tem a função Médico entra direto no PEP (`/medico/`), mesmo que também seja recepcionista ou gerente: em `Usuario::inicio()` o teste `self.e_medico()` passou para o topo (≈ mudar o `LOGIN_REDIRECT_URL` conforme o grupo). Usei `e_medico()` e não `pode(PEP)` porque o Admin passa em todo `pode()` e iria parar no PEP sem ser médico.
- No menu lateral, "Médico (PEP)" passou a ser o primeiro item.

### 2.27 Consulta atendida não muda mais (18/12/2026)

- Regra do dono: consulta com status "Atendido" não pode ser editada nem mudar de status (antes dava para editar e para "Desfazer").
- No Rust, a checagem está nas 3 views que mudam o agendamento (`editar_agendamento`, `editar_agendamento_submit`, `mudar_status`), com a mensagem numa `const ATENDIDO_FIXO: &str` (≈ uma constante de módulo no Python). Esconder o botão no template não basta: quem barra é a view (≈ checar no `form_valid`/`dispatch`, não só no template).
- Nos templates (`{% if a.status != "Atendido" %}`): sem "Editar" na ficha, na lista de agendamentos e no menu "⋯" da Recepção; na lista, o status vira texto em vez de select; na Recepção, a linha atendida fica sem o menu "⋯" (o "Desfazer" saiu).
- SOAP e receita também travam depois de "Atendido": em `salvar_prontuario` e `emitir_receita` a condição virou `!e_medico_da_consulta(...) || agendamento.status == "Atendido"` (o `||` do Rust é o `or` do Python). Na tela nada mudou: os forms do PEP só aparecem para a consulta que está no consultório.

### 2.28 Ajustes de UI/UX, barra lateral e cabeçalhos (18/12/2026, feito pelo Gemini)

- Ajustes cirúrgicos nos templates, mantendo layout e paleta intactos (sem mexer no Rust):
  - **Textos e ícones**: marca padronizada na gaveta mobile (`Dr.` igual ao cabeçalho e ao `base_auth.html`, com `min-w-0`/`shrink-0` para o ícone não achatar); subtítulo de *Recepção* corrigido para **Agenda do dia** (auditoria fica em Configurações); *Agendamentos* com ícone `calendar-days` e subtítulo **Consultas e horários**; hover dos ícones padronizado para `brand`; comentário do link da marca atualizado.
  - **Contraste**: subtítulos dos itens subiram para `text-slate-500 dark:text-slate-400` e no item ativo acompanham o destaque (`data-aba-sub`).
  - **Acessibilidade e mobile**: gaveta fechada fora do foco via `Tab` (`visibility: hidden` + `aria-hidden="true"`), trava do scroll de fundo ao abrir, `aria-expanded`/`aria-controls` no botão hambúrguer (e `aria-controls` no desktop), foco vai para o botão de fechar e volta ao botão do menu no `Esc`, sincronização automática no `matchMedia('(min-width: 768px)')`; no header mobile o botão de tema mostra só o ícone (`< 640px`) para dar espaço ao nome da clínica.
  - **Segurança/permissões na UI**: `Sair da conta` agora abre um `<dialog id="modalSair">` de confirmação para evitar logout acidental; o atalho `Ctrl+K`/`/` só redireciona para `/recepcao/pacientes/#busca` se `usuario.ve_pacientes()` for verdadeiro.
  - **Correção do `sticky` da barra lateral**: `overflow-x: hidden` em `html`/`body` cria um contêiner de rolagem e quebra o `position: sticky` (fazendo o `<aside>` parar na altura da primeira dobra da tela ao rolar). Trocado por `overflow-x: clip` (`overflow-x-clip`) em `html`, `body` e `main`, mantendo a proteção contra rolagem horizontal e deixando cabeçalho e menu lateral fixos acompanhando toda a página.
  - **Alinhamento do cabeçalho das páginas**: nas 7 telas internas com link `← Voltar` (`acessos`, `medicos`, `pacientes`, `paciente_editar`, `paciente_ficha`, `agendamentos`, `agendamento_editar`), o link saiu do lado do `<h1>` e foi empilhado acima dele (`space-y-1`), alinhando link, título e subtítulo na mesma coluna à esquerda.
  - **Agrupamento da barra lateral para Admin**: os 5 links saíram de uma única seção `"Clínica"` e foram separados em **Atendimento** (*Médico (PEP)*), **Recepção** (*Agenda do dia* `/recepcao/`, *Agendamentos*, *Pacientes*) e **Administração** (*Configurações* — subtítulo *Acessos e auditoria*), com divisórias sutis (`first:border-t-0 first:pt-0`) e cada seção renderizada só se o usuário tiver permissão.

### 2.28 Tela de Chamados (18/12/2026)

- O alerta amarelo "Chamado do consultório" (que aparece na Agenda do Dia quando o médico clica em "Solicitar Próximo") ganhou uma rota própria: `/recepcao/chamados/`, item "Chamados" no menu. O alerta da Agenda do Dia continua.
- A view `chamados` (em `src/views/recepcao.rs`) pega as consultas de hoje e fica só com as "Solicitado à Recepção": `chamados.retain(|a| a.status == "Solicitado à Recepção")` ≈ `[a for a in agenda if a.status == ...]` (o `retain` filtra a própria lista, sem criar outra).
- No template, o primeiro (`chamados.first()`, ≈ `chamados[0] if chamados else None`) aparece grande como "Próximo paciente"; os outros vêm de `chamados.iter().skip(1)` (≈ `chamados[1:]`).
- O cartão do alerta virou o include `recepcao/_chamado.html`, usado nas duas telas. Para o botão voltar para a tela certa, cada página define `{% let voltar = "..." %}` antes do include (≈ `{% include ... with voltar="..." %}` do Django), e `destino()` passou a aceitar `/recepcao/chamados/`.
- A tela usa a mesma atualização automática com som (`vigiarAgenda`).

### 2.29 Nome e função no rodapé do menu (18/12/2026)

- O cartão do rodapé do menu lateral trocou o rótulo "Usuário ativo" pelas funções da pessoa: nome do `Perfil` em cima e, embaixo, `{{ usuario.funcoes|join(" • ") }}` (ex.: "Admin • Gerente • Recepcionista"). O filtro `join` do Askama é o mesmo do Django.

### 2.30 Telefone e CPF padronizados, com dígito verificador (18/12/2026)

- Igual ao `clientes/utils.py` do sistemasg_white: `normalizar_telefone(&str) -> String` em `src/models.rs` deixa só os dígitos, tira o `55` e formata por tamanho (`(11) 98765-4321`, `(11) 3456-7890`, `98765-4321`, `3456-7890`); fora disso grava como veio.
- O CPF (no sistemasg_white não era padronizado) ganhou `normalizar_cpf(&str) -> Result<String, &'static str>`: `Ok("529.982.247-25")` ou `Err("mensagem")`. O `Result` do Rust ≈ levantar `ValidationError` no `clean_cpf()`: o erro é um valor que a view tem que tratar, o compilador não deixa esquecer.
  - Dígito verificador: soma dos 9 primeiros dígitos × pesos 10..2, `× 10 % 11` (10 vira 0) = 10º dígito; o mesmo com os 10 primeiros e pesos 11..2 = 11º. `111.111.111-11` passa na conta mas é recusado.
  - Na view: `dados.cpf.as_deref().map(normalizar_cpf).transpose()` transforma `Option<Result<..>>` em `Result<Option<..>>` (CPF vazio continua `None`, CPF errado vira o erro da tela).
- O Cot não tem `save()` para sobrescrever (no Django seria no `Model.save()`), então as duas views que gravam paciente chamam as funções antes de salvar.
- Busca do agendamento: o texto digitado também é padronizado, então `52998224725` acha `529.982.247-25` e `11987654321` acha `(11) 98765-4321`.
- `#[test]` novos: `padroniza_telefone` e `confere_cpf` (`cargo test`).
- Dados antigos: os CPFs inventados dos pacientes de teste foram trocados por CPFs válidos gerados; o `123.456.789-00` do Carlos Alberto (cadastrado por você) é inválido e ficou.

### 2.31 Banco na pasta `data/` e porta para o Docker (18/12/2026)

- O `db.sqlite3` saiu da raiz e foi para `data/db.sqlite3` (`url = "sqlite://data/db.sqlite3?mode=rwc"` no `config/dev.toml` e no `prod.toml.example`). No Docker, essa pasta vira o volume, e o banco sobrevive quando o container é recriado. O `mode=rwc` cria o arquivo, mas não a pasta, por isso existe o `data/.gitkeep`; o `.gitignore` já ignora o `*.sqlite3`.
- ≈ Django: trocar o `NAME` do `DATABASES` em `settings.py` para `BASE_DIR / "data" / "db.sqlite3"`.
- Porta: `#[cot::main]` só aceita `fn main() -> impl Project` devolvendo o projeto. O `cot::run_at(...)` é outro jeito de subir (async, recebe um `Bootstrapper`) e não combina com a macro. A porta vai na linha de comando: `cargo run -- -l 0.0.0.0:8050`. O `--` separa os argumentos do cargo dos do programa, e o `0.0.0.0` é obrigatório dentro do container (≈ `runserver 0.0.0.0:8050`).

### 2.32 "Acessos" vira "Usuários" + troca de senha (18/12/2026)

- Só os textos mudaram (título, cartão das Configurações, subtítulo do menu, modal "Editar usuário"); a rota continua `/controle/acessos/` e o código continua `acessos_page`/`acessos_submit`.
- **Troca de senha** pelo Admin, no mesmo modal: dois campos opcionais (`senha: Option<Password>`, `confirmar_senha`). Em branco → `None` → nada muda. Preenchido → mínimo 8 caracteres e as duas iguais (mesmas regras do `/cadastro/`), conferido **antes** de gravar funções/perfil, para não salvar pela metade.
- ≈ Django: `user.set_password(senha); user.save()`. No Cot: `conta.set_password(&senha); conta.save(&db).await?` (o `set_password` gera o hash argon2; `save` vem do trait `Model`).
- `let Some(mut conta) = ... else { return ... };` (let-else): pega o usuário e já sai se não existir, ≈ `get_object_or_404`.
- Testado na porta 8888: senha curta e senhas diferentes recusadas com mensagem; em branco mantém a senha; senha nova funciona no login e a antiga deixa de funcionar.

### 2.33 Trocar minha senha (18/12/2026)

- **Modal** `<dialog id="modalSenha">` no `base_painel.html` (abre de qualquer página pelo ícone de chave dentro do cartão do usuário, no rodapé do menu), que posta em `POST /senha/` (`senha_submit` em `src/views/auth.rs`). ≈ `PasswordChangeView` do Django, mas sem página própria.
- Pede a **senha atual** (`DatabaseUser::authenticate`, ≈ `user.check_password`), para quem encontrar a tela aberta não conseguir trocar. Depois as mesmas regras do cadastro (8 caracteres, as duas iguais) e `set_password` + `save`.
- **Resposta**: como o form está num modal de qualquer página, a view redireciona de volta (`voltar` = `location.pathname`, preenchido pelo JS ao abrir) com `?senha=<código>` (`trocada`, `atual`, `curta`, `difere`). O `avisoSenha()` do base lê o código, tira da URL (`history.replaceState`), mostra o toast de sucesso ou reabre o modal com a mensagem. Só códigos fixos vão na URL (nada de texto livre → sem XSS) e o `voltar` só aceita caminho interno (`/...`, não `//site.com`), ≈ `url_has_allowed_host_and_scheme` do Django.
- **Sessão**: o Cot guarda na sessão um hash que depende da senha; trocou a senha, a sessão antiga fica inválida e a pessoa é deslogada no próximo clique. `auth.login(Box::new(conta))` grava o hash novo (≈ `update_session_auth_hash(request, user)`). O mesmo foi feito no modal de Usuários quando o Admin troca a **própria** senha.
- `Box::new(conta)`: o `login` recebe `Box<dyn User>` ("qualquer tipo que implemente o trait `User`", ≈ duck typing com contrato); o `Box` põe o valor no heap para caber num tipo de tamanho desconhecido.
- Testado na porta 8888: senha atual errada, nova curta e confirmação diferente voltam para a página com o código; `voltar=//evil.com` é ignorado; troca certa mantém a sessão, a senha antiga deixa de entrar e a nova entra; o JS da página passa no `node --check`.

### 2.34 Financeiro: rota e tela prontas, sem dados (18/12/2026)

- Seguiu a receita de "área nova" que estava no próximo passo 7: constante `FINANCEIRO = ["Gerente"]` em `src/views.rs` (Admin entra pelo `pode()`), atalho `ve_financeiro()` para o menu, módulo `src/views/financeiro.rs` (`pub mod financeiro;`), rota `/financeiro/` e template `templates/financeiro/painel.html`.
- ≈ Django: `startapp financeiro` + `path("financeiro/", views.painel)` + `@permission_required` — só que sem models ainda.
- A tela é um esqueleto: 4 cartões ("Recebido hoje", "A receber", "Despesas do mês", "Repasses do mês") com "R$ —", tabela de Lançamentos vazia e "Novo lançamento" desativado. Quando vierem os models, a view passa os valores e o template troca o "—".
- Menu: link "Financeiro" (ícone `wallet`) na seção **Administração**, que agora aparece para quem tem Financeiro **ou** Configurações.
- Testado na porta 8888: Admin e Gerente abrem (200) e veem o link; médico é mandado de volta para o PEP; sem login → `/sair/`.

### 2.35 Função "Chamados" (modo TV) (18/12/2026)

- Pedido do dono: **Chamados** virou uma função própria para um usuário dedicado só a exibir a tela `/recepcao/chamados/` (modo TV, só visualização). **Recepcionista** e **Admin** também acessam e continuam com o botão "Confirmar encaminhamento".
- **Permissões** (`src/views.rs`): nova constante `CHAMADOS: &[&str] = &["Chamados", "Recepcionista"]` (Admin entra pelo `pode()`), método `ve_chamados()` e novo `else if self.pode(CHAMADOS) { "/recepcao/chamados/" }` em `inicio()` (para quem só tem `Chamados` cair direto na tela ao logar).
- **Views** (`src/views/recepcao.rs`): `chamados()` agora checa `super::CHAMADOS`; `estado_do_dia()` ganhou um `else if u.pode(super::CHAMADOS)` que devolve **só** as consultas em `"Solicitado à Recepção"` (o mínimo necessário para atualizar a TV e tocar o aviso sonoro); `mudar_status()` não mudou — continua barrando quem não tem `AGENDA` (ou não é o médico da consulta).
- **Formulários** (`src/views/controle.rs`, `src/views/auth.rs`, `templates/controle/_funcoes.html`, `templates/controle/acessos.html`): checkbox `chamados` em `AcessoForm`, `CadastroForm`, `marcadas()` e no JS `editarAcesso()`.
- **Templates**: em `base_painel.html`, o link *Chamados* agora usa `usuario.ve_chamados()` (e a seção *Recepção* aparece se `ve_agenda() || ve_chamados() || ve_pacientes()`); em `recepcao/chamados.html` e `recepcao/_chamado.html`, o botão "Confirmar encaminhamento" fica dentro de `{% if usuario.ve_agenda() %}` (usuário só de `Chamados` não vê botão).
- **Sem barra lateral no modo TV**: adicionado `Usuario::so_chamados()` em `src/views.rs` (`funcoes.len() == 1 && funcoes[0] == "Chamados"`). Quando verdadeiro, `base_painel.html` não renderiza `<aside>`, botões de menu nem backdrop, liberando toda a tela e exibindo um botão **Sair** no cabeçalho (mantendo o `modalSair`). Quem tem `Chamados` + outra função continua vendo a barra lateral normalmente.
- ≈ Django: mais um grupo `"Chamados"` + checagem `user.groups.filter(name__in=CHAMADOS).exists()` + `LOGIN_REDIRECT_URL` apontando para `/recepcao/chamados/`.

### 2.36 Triagem de pré-atendimento (18/12/2026)

- **Model + migração** (`src/models.rs`, `src/migrations/m_0011_auto_20261218_194039.rs`): novo model `Triagem` (uma por `Agendamento`, ligada por `ForeignKey<Agendamento>`) e constante `RISCO = ["Normal", "Prioridade", "Urgente"]`. Todos os campos são `Option<String>` (nenhum obrigatório): `queixa`, sinais vitais (`pressao`, `frequencia`, `temperatura`, `saturacao`, `peso`, `altura`), `alergias`, `medicacoes`, `risco` e `atualizado_em`. O bloco falso `remove_model(...usuario)` foi apagado da migração nova.
- **Views e rota** (`src/views/recepcao.rs`, `src/main.rs`): `GET/POST /recepcao/agendamentos/{codigo}/triagem/` (`triagem_page`, `triagem_submit`, `TriagemForm`, `triagem_da_consulta`). Permissão: `RECEPCAO` (`Recepcionista` e `Admin`). Faz *update_or_create* igual ao `Prontuario`, valida `risco` contra `RISCO` e recusa consulta `"Atendido"`.
- **Agenda do Dia** (`templates/recepcao/painel.html`): exibe botão **Triagem** / **Editar triagem** para pacientes em `"Confirmado"`, `"Aguardando na recepção"`, `"Na recepção"` ou `"Em triagem"` (e também no menu `"⋯"` para consultas ativas), além do selo com o risco quando já preenchida (`triagens: HashMap<String, String>`).
- **Status `"Em triagem"` e bloqueio de chamada** (`src/models.rs`, `src/views/recepcao.rs`, `src/views/medico.rs`, `_status.html`, `triagem.html`, `medico/painel.html`): `STATUS` ganhou `"Em triagem"` (agora `[&str; 10]`, sem migração). Na tela de triagem há dois botões (**Salvar em triagem** → `"Em triagem"`, **Salvar e liberar p/ médico** → `"Na recepção"`); na Agenda há **Colocar em triagem** (no menu `"⋯"`) e **Liberar p/ médico**. O PEP já ignora `"Em triagem"` ao escolher `proximo` (e avisa *"Há paciente em triagem — aguarde a liberação pela recepção."*), e `mudar_status()` também recusa ir de `"Em triagem"` direto para `"Solicitado à Recepção"` ou `"Em Atendimento"`.
- **Visualização clínica** (`src/views/medico.rs`, `templates/medico/painel.html`, `templates/recepcao/paciente_ficha.html`): a triagem aparece acima do SOAP no PEP e no histórico da ficha do paciente (alergias em destaque vermelho e badge de risco colorido).

### 2.37 Confirmação ao salvar o prontuário (18/12/2026)

- Em `templates/medico/painel.html`, salvar o SOAP agora abre um `<dialog id="modalConfirmarSoap">` nativo (sem mudança no Rust).
- Quando a consulta não tem nenhuma receita registrada (`data-sem-receita="1"` via `receitas.is_empty()`), o modal destaca o alerta âmbar **"Prescrição vazia: nenhuma receita foi registrada nesta consulta. Está certo disso?"** e muda o botão para **Sim, salvar sem receita**.
- Ao confirmar, `formSoap.submit()` envia direto sem disparar o `onsubmit` de novo.

### 2.38 Voz nativa nos Chamados e recepção silenciosa (18/12/2026)

- **`vigiarAgenda(avisos, opcoes)`** (`templates/base_painel.html`): ganhou `{ som: false }` (desliga o ding-dong sem afetar o toast nem o PEP) e `{ aoAvisar: (a, tocou) => ... }`.
- **Recepção sem áudio** (`templates/recepcao/painel.html`): passa `{ som: false }`, mantendo só o toast e a atualização automática da tabela.
- **Voz nativa em `/recepcao/chamados/`** (`templates/recepcao/chamados.html`): usa a **Web Speech API** (`window.speechSynthesis`, zero dependência externa), preferindo voz `pt-BR` instalada no sistema/navegador. Toca o ding-dong e, 600 ms depois, fala `"Atenção, <paciente>. Por favor, dirigir-se ao consultório de <médico>."`. Inclui botões **Ativar / Testar voz** (destrava o áudio na TV) e **Silenciar voz** (salvo no `localStorage`, chave `medflow_2027_chamados_mudo`).

### 2.39 Impressão direta da receita em HTML (18/12/2026)

- Pedido do dono: **não** baixar `.docx` na máquina do médico — abrir pronto para o navegador imprimir direto, sem depender de LibreOffice.
- **Novo template** `templates/medico/receita_imprimir.html`: página A4 autocontida em CSS puro (`@page { size: A4; }`, `@media print`), sem sidebar e sem CDN externo. Exibe cabeçalho da clínica, paciente, data de nascimento, lista numerada de remédios/posologias, assinatura com médico/especialidade/CRM e data/hora de emissão. Tem barra de ações (`.no-print`) com **Imprimir** e **Fechar**, e dispara `window.print()` automaticamente ao carregar.
- **`src/views/medico.rs`**: `documento_receita()` passou a devolver `ReceitaImprimirTemplate` (HTML) mantendo as mesmas travas de permissão (`medico_logado` + `atende`). Os links em `medico/painel.html` e `paciente_ficha.html` abrem em nova aba (`target="_blank" rel="noopener"`).
- `src/documentos.rs`, `documentos/timbrado.docx` e a dependência `zip` do `Cargo.toml` foram removidos depois da troca para impressão em HTML.

### 2.40 Ajustes finais de UX: PEP, busca/ordenação de agendamentos e máscaras (18/12/2026)

- **Retirado "Atendendo como" do PEP** (`templates/medico/painel.html`): cabeçalho mais limpo; para Admin sem médico ligado continuam os cartões de escolha, e com médico aberto e mais de um cadastrado aparece só um link **Trocar médico**.
- **Busca, filtro e ordenação em `/recepcao/agendamentos/`** (`templates/recepcao/agendamentos.html`): formulário de novo agendamento movido para modal (`<dialog id="modalAgendamento">` com `overflow-visible` para não cortar o autocomplete de paciente), aberto pelo botão **Novo agendamento**; campo de busca (ignora acento/maiúscula e procura apenas em paciente, médico, observação, status e data — sem vazar opções de `<select>`), filtro por **Data** (com atalho **Hoje** usando fuso local), filtro por status, botão **Limpar**, seletor **Ordenar por**, contador `X de Y` e cabeçalhos clicáveis (`↑`/`↓`).
- **Máscaras de telefone e CPF nos formulários** (`templates/base_painel.html`, `pacientes.html`, `_form_paciente_editar.html`): `formatPhoneBR()` (padronizado com hífen, igual ao backend) e `formatCpfBR()` aplicados automaticamente via listener delegado em `document` (`input[name="telefone"][type="tel"]` e `input[name="cpf"]`), com `inputmode="numeric"` e `maxlength="15"`/`"14"`.

### 2.41 Agendamento rápido e "Cadastrar e agendar" (18/12/2026)

- **`src/views/recepcao.rs`**: `PacienteForm` ganhou `acao: Option<String>` (com `"agendar"` e permissão `AGENDA`, `pacientes_submit` redireciona para `/recepcao/agendamentos/?paciente={codigo}`); `agendamentos_page` lê `?paciente=<codigo>` via `UrlQuery` e passa `paciente_pre: Option<Paciente>` para o template.
- **`templates/recepcao/pacientes.html`**: botão **Cadastrar e agendar** no modal `modalPaciente` e botão **Agendar** em cada linha da lista (visíveis só com `usuario.ve_agenda()`).
- **`templates/recepcao/agendamentos.html`**: quando vem `?paciente=<codigo>`, pré-seleciona o paciente no modal `modalAgendamento` (inclusive os dados no card verde), abre o modal automaticamente focando o campo de médico e limpa a query string com `history.replaceState`.
- **Correção visual do modal 2×2**: substituída a classe arbitrary do Tailwind por CSS explícito (`.campos-agendamento`) e adicionado `[hidden] { display: none !important; }` em `base_painel.html` para o card `#paciente_info` nunca aparecer enquanto vazio.

### 2.42 Imagens estáticas em `static/img/` (18/12/2026)

- **No Cot (comparando com o Django)**: em vez de apenas colocar na pasta `static/` (onde o Django descobre arquivos em `STATICFILES_DIRS` / `collectstatic`), no Cot 0.8 você declara cada arquivo em `impl App::static_files()` usando a macro `cot::static_files!(...)` em `src/main.rs`. A vantagem é que os arquivos são **embutidos dentro do executável** na compilação e servidos em `/static/...` pelo `StaticFilesMiddleware` (que já estava ativo).
- **Arquivos registrados** (`static/img/`, 10 arquivos): `favicon.ico`, `favicon.png`, `favicon.svg`, `icon.svg`, `medflow-icon.png`, `medflow-icon.svg`, `medflow-logo-dark.png`, `medflow-logo-dark.svg`, `medflow-logo.png` e `medflow-logo.svg`.
- **Templates atualizados** (com `?v=2` para forçar atualização no cache de 1 ano do navegador):
  - `templates/base_painel.html`, `templates/base_auth.html` e `templates/paciente/painel.html`: favicon (`favicon.svg` + `favicon.png` + `favicon.ico` + `apple-touch-icon` `medflow-icon.png`) e `<img src="/static/img/icon.svg?v=2">` com `object-contain` (sem `rounded-*`/`shadow-sm`, pois o escudo tem fundo transparente).
  - `templates/medico/receita_imprimir.html`: favicon (`favicon.svg`/`png`/`ico`) e logo `<img src="/static/img/medflow-logo.svg?v=2">` (`height: 56px`) no cabeçalho do receituário.
- **URL direta vs `static_files.url_for()`**: como o Askama não tem *context processor* global como o Django, usar `/static/img/...` direto evita adicionar um campo `static_files: StaticFiles` em toda struct de template. Se quiser *cache-busting* automático com `?v=<hash>` no futuro (como o `{% static %}` com `ManifestStaticFilesStorage`), basta passar `static_files: StaticFiles` nos templates que precisarem.
- **Nota de tamanho**: os PNGs (`medflow-icon.png` ~207 KB, `medflow-logo.png` ~194 KB, `medflow-logo-dark.png` ~150 KB) ficam embutidos no binário; se quiser reduzir o tamanho no futuro e não precisar deles, basta manter só os SVGs.

### 2.43 Reset e seed do banco de dados (18/12/2026)

- Backup salvo em `/tmp/db.sqlite3.bak` fora do repositório.
- Apagados todos os registros clínicos e demais usuários, mantendo apenas o login `fernando` (`Admin`, hash original e perfil preservados).
- Populados **100 médicos** (`CRM-SP 100001`–`100100`, `usuario = NULL`) e **20.000 pacientes** (CPFs matematicamente válidos), sem agendamentos/triagens/prontuários/receitas.
- Em seguida, a tabela `projeto_piloto__paciente` foi reduzida para os **200 primeiros pacientes** (19.800 removidos), mantendo os 100 médicos, 1 usuário e 0 agendamentos (`PRAGMA foreign_key_check` sem erros).

### 2.44 Banco populado com dados clínicos (19/12/2026)

- Script [scripts/popular.py](scripts/popular.py) (≈ um `manage.py loaddata`/seed do Django, mas escrevendo direto no SQLite). Precisa de `argon2-cffi` (`pip install argon2-cffi`), porque o `DatabaseUser` do Cot guarda a senha em Argon2id. Ao rodar de novo, **apaga** agendamentos/triagens/SOAP/receitas e recria.
- Backup antes do seed: `data/backup-2026-12-19.sqlite3`.
- Datas gravadas como `AAAA-MM-DD HH:MM:SS`, o mesmo texto que o sqlx usa para `NaiveDateTime`; o filtro "de hoje" (`$data_hora >= inicio`) compara esse texto.
- Resultado (refeito no mesmo dia com só **100 pacientes e 10 médicos**; o script apaga os outros pelo id): ~4,6 mil agendamentos (120 dias atrás até 30 dias à frente, sem domingo, sem dois no mesmo horário para o mesmo médico), ~3 mil triagens e SOAPs (com CID), ~4,1 mil receitas. Hoje (19/12) tem consultas em todas as etapas do fluxo.
- Completados nos pacientes CPF, e-mail e convênio que faltavam; telefones dos médicos.
- Logins de teste, senha `medflow123`: `recepcao`, `recepcao2` (Recepcionista), `gerente`, `tv` (Chamados), `dr.luiz`, `dr.vanessa`, `dr.vitor`, `dr.valentina`, `dr.henrique` (Médico, ligados aos 5 primeiros médicos).
- XML de teste dos convênios: `python3 scripts/convenios_xml.py data/db.sqlite3 data/convenios-teste.xml` (só biblioteca padrão, `xml.etree` ≈ montar o XML na mão no Django). Para cada convênio: totais, pacientes e os atendimentos com médico, CID e quantidade de receitas.

### 2.45 Busca na Agenda do Dia (19/12/2026)

- Campo de busca no cabeçalho da tabela "Agenda do Dia" (`templates/recepcao/painel.html`), filtrando **só no navegador** (sem mudar o Rust), como a busca de `agendamentos.html`: compara o texto da linha inteira (horário, paciente, telefone, médico, especialidade, convênio, status), sem acento e sem diferenciar maiúsculas.
- O termo fica guardado em JS (`termosBusca`) fora do `<div id="conteudo">`: a atualização automática (`vigiarAgenda`) troca esse div a cada mudança, e o `initView()` devolve o texto ao campo e refaz o filtro. Sem isso a busca sumiria a cada 5 s.
- Também na **Fila do Dia do PEP** (`templates/medico/painel.html`). Para não repetir o código, o filtro virou uma função só no `base_painel.html`, `ligarBusca(idCampo, seletorItens, idAviso)` (≈ um template tag/`include` reutilizado no Django), chamada no `initView()` de cada página.
- Limpeza: apagados `data/convenios-teste.xml` (gera de novo com o script acima) e as imagens sem uso `static/img/*-grande.png`.

### 2.46 Fim do status "Aguardando na recepção" (20/12/2026)

- Era igual a "Confirmado": nenhum botão levava a ele e as telas mostravam os mesmos botões. Ficam 9 status: Agendado → Confirmado → Na recepção (Check-in) → Em triagem (opcional) → Solicitado à Recepção → Em Atendimento → Atendido, mais Faltou e Cancelado.
- Saiu dos templates (`recepcao/painel.html`, `recepcao/_status.html`, `base_painel.html`) e do `scripts/popular.py`; as 9 consultas do banco com esse status viraram "Confirmado" (`UPDATE` direto no SQLite, sem migração: o status é texto, não é coluna nova).
- **Passo seu no Rust**: apagar a linha em `STATUS` (`src/models.rs`) e trocar `[&str; 10]` por `[&str; 9]`. Em Rust o tamanho faz parte do tipo do array (≈ uma tupla de tamanho fixo no Python), então o compilador recusa se o número não bater com os itens.
- Feito. O primeiro build ainda falhou com `expected an array with a size of 10, found one with a size of 9`: o campo `status_opcoes: [&'static str; 10]` da struct do template de agendamentos (`src/views/recepcao.rs`) também tinha o tamanho escrito. Lição: ao mudar o tamanho de um array, procurar `; 10]` no projeto todo (ou usar fatia `&'static [&'static str]`, que aceita qualquer tamanho).

### 2.47 Botão "Novo agendamento" na Agenda do Dia (20/12/2026)

- Botões **Novo agendamento** e **Ver todos os agendamentos** (este era o link "Ver todos / agendar") no título da tabela "Consultas de hoje" (`templates/recepcao/painel.html`).
- O "Novo agendamento" abre o **modal na própria Agenda do Dia**. Para isso:
  - O modal saiu de `agendamentos.html` para o include `templates/recepcao/_modal_agendamento.html` (≈ `{% include %}`), usado nas duas páginas.
  - Bloco novo `{% block fora_conteudo %}` no `base_painel.html`, **fora** do `<div id="conteudo">`: a atualização automática (`vigiarAgenda`) troca o `#conteudo` a cada mudança, e um modal lá dentro perderia o JS do autocomplete (HTML trocado não roda `<script>` de novo).
  - Rust (`src/views/recepcao.rs`): `RecepcaoTemplate` ganhou `medicos` (o `<select>` do modal) e `editando: None` (o include pede). O `agendamentos_submit` redireciona para `destino(dados.voltar.as_deref())` em vez de sempre `/recepcao/agendamentos/` (≈ `redirect(request.POST.get("next"))` com lista do que é aceito: um endereço externo cai na lista de agendamentos). O campo `voltar` já existia no `AgendamentoForm` (usado na edição); o JS do modal preenche com `location.pathname`.
  - Se der erro (horário ocupado etc.), a mensagem aparece na página de Agendamentos, como antes.

### 2.48 Modais centralizados e login mais alto (20/12/2026)

- **Modal no topo**: o "Novo paciente" (e outros dentro de um `space-y-*`) abria grudado no topo. O `space-y-5` do Tailwind põe `margin-top` em todo filho, inclusive no `<dialog>`, e o navegador centraliza o modal justamente com `margin: auto`. Correção de uma linha para todos, no `<style>` do `base_painel.html`: `dialog:modal { margin: 2.5rem auto auto !important; }` (`:modal` = só o dialog aberto com `showModal()`). Primeiro ficou `margin: auto` (centro da tela), mas o dono preferiu todos **perto do topo**: 2.5rem (40px) em cima, `auto` dos lados (centraliza na horizontal) e embaixo.
- **Login**: o `<body>` do `base_auth.html` (vale para login e cadastro) trocou `items-center` (centro da tela) por `items-start pt-10`: a marca começa a 40px do topo, igual aos modais.

### 2.49 Modais padronizados (20/12/2026)

- Todos os modais seguem o mesmo molde: `<dialog>` com borda, `p-5 space-y-4`; **cabeçalho** = título `font-bold text-base` + botão X, com linha embaixo (`pb-3 border-b`); **rodapé** = botões à direita com linha em cima (`pt-3 border-t`); **Cancelar** e botão principal no mesmo tamanho (`px-4 py-2.5 text-sm`). As cores do botão principal continuam por contexto: verde na recepção/receita, azul (`brand`) em senha/usuários/SOAP, vermelho em Sair.
- O "Editar paciente" ganhou **Cancelar**. O form é um include usado também na página de erro (`paciente_editar.html`), então o botão faz `this.closest('dialog')`: no modal fecha, na página volta (`history.back()`).
- Pegadinha do `space-y-*`: ele dá margem a todo irmão que não tem o atributo `hidden`, e `<input type="hidden">` **não** tem esse atributo. Como 1º filho do form do agendamento, ele empurrava o título 16px para baixo; foi para depois do cabeçalho.

### 2.50 Calendário do médico no "Novo agendamento" (20/12/2026)

- Ao escolher o médico no modal aparece um calendário do mês: cada dia mostra quantas consultas ele já tem (`•3`); clicar no dia lista os horários de 08:00 a 18:00 de 30 em 30 min (ocupado = riscado; passado = apagado); clicar num livre preenche "Data e hora". Digitar a data à mão leva o calendário para aquele dia. Dias e meses passados ficam desativados.
- **Rust** (escrito pelo Claude a pedido do dono): `views::recepcao::agenda_medico` + rota `GET /recepcao/agenda-medico/?medico={codigo}&mes=2026-12` em `main.rs`. Mesma receita do `buscar_pacientes`: checa a área `AGENDA`, lê a query string com `UrlQuery<HashMap<String, String>>` (≈ `request.GET`), devolve `Json` de `Vec<BTreeMap>` (≈ `JsonResponse(list_of_dicts, safe=False)`). Só manda `inicio` e `fim` de cada consulta não cancelada: o nome do paciente não sai do servidor.
- Novidades de Rust ali:
  - `use chrono::Datelike;` dentro da função: o método `.with_day(1)` só existe com o trait importado (em Python o método está sempre no objeto; em Rust, métodos de trait precisam do `use`).
  - `inicio + chrono::Months::new(1)` ≈ `relativedelta(months=1)`: soma um mês certo (dezembro → janeiro do ano seguinte).
  - `let Some(medico) = ... else { return ... };` ≈ `if medico is None: return ...`, já desembrulhando o valor.
- O expediente 08:00–18:00 é fixo no JS (`PRIMEIRO`/`ULTIMO`/`PASSO`, hoje no `_calendario_medico.html`, com comentário `shortcut:`): o sistema ainda não guarda o horário de trabalho de cada médico. Quando guardar, é trocar essas constantes por dados do servidor.
- Depois foi também para a tela de **editar agendamento**: o HTML + JS saiu do modal para o include `templates/recepcao/_calendario_medico.html` (≈ `{% include %}` do Django), usado nos dois lugares. O JS acha o médico e a data pelo `<form>` em volta (`caixa.closest('form')`), então serve para qualquer um dos dois forms.
- Editando, a própria consulta não pode aparecer como ocupada: o include usa a variável `editando` (a mesma do `_campos_agendamento.html`) para pôr `data-ignorar` (data/hora original) e `data-medico` no calendário, e o JS tira essa consulta da lista (só se o médico ainda for o mesmo). Ao abrir a tela, o calendário já mostra o dia da consulta com o horário dela marcado. Nada mudou no Rust.
- Agendamento **não acontece no passado** (regra do dono, 20/12): o calendário desativa dias e horários que já passaram, também na edição. Editando uma consulta que já está no passado (ex.: "Faltou" em agosto), o calendário abre no mês atual, para remarcar; antes abria em agosto com tudo desativado e parecia travado.

### 2.51 Data no passado barrada no servidor + lista de agendamentos paginada (20/12/2026)

- **Checagem no servidor** (escrita pelo Claude a pedido do dono): o calendário só ajuda, a data ainda pode ser digitada no campo. Em `src/views/recepcao.rs`:
  - `agendamentos_submit`: `if dados.data_hora < chrono::Local::now().naive_local()` → volta para a tela com a mensagem `NO_PASSADO` (≈ `clean_data_hora()` levantando `ValidationError`).
  - `editar_agendamento_submit`: a mesma conta, mas **só se a data mudou** (`dados.data_hora != agendamento.data_hora`): corrigir a observação de uma consulta antiga continua valendo. Mudar status (Faltou, Atendido...) é outra rota e não muda.
  - Testado com POST: novo no passado → erro; novo no futuro → grava; editar consulta antiga sem mexer na data → grava; mudar para outro dia passado → erro.
- **Lentidão na página Agendamentos**: ela mandava os 4.556 agendamentos de uma vez (4,6 MB de HTML, 1.593 `<select>` de status com 14 mil `<option>`). Medido no Firefox: ~2,2 s até o `DOMContentLoaded` e ~0,3 s travado a cada letra da busca (o JS reordenava e recolocava as 4,5 mil linhas). O servidor não era o problema (0,17 s); era o tamanho da página.
- Correção (≈ `Paginator` + `django-filter` no Django): o filtro foi para o servidor e a página manda **50 linhas** (~140 KB; abre em ~0,6 s).
  - A barra de filtros virou um `<form method="get">` com `name=` nos campos: `?q=&de=&status=&ordem=&pagina=`. O Rust lê com o mesmo `UrlQuery<HashMap<String, String>>` (≈ `request.GET`) e monta um `FiltroAgenda`.
  - "Data" virou **"A partir de"** (escolha do dono): sem o parâmetro na URL (acabou de abrir) = hoje; com ele vazio (a pessoa apagou a data) = todo o histórico. Essa data filtra no banco (`query!(Agendamento, $data_hora >= desde)`); busca e status filtram em memória, porque o nome do paciente/médico está em outra tabela (o `query!` do Cot 0.8 não faz join). Comentário `shortcut:` no código: com dezenas de milhares de agendamentos, filtrar no SQL.
  - Busca sem acento e sem maiúscula: `models::sem_acento()` (≈ `Lower(Unaccent())` do Postgres), com teste (`cargo test tira_acento`).
  - Ordem: `sort_by_cached_key(|l| (chave, l.data_hora))` (≈ `.order_by(campo, "data_hora")`); `cached` porque a chave (`sem_acento` do nome) é calculada uma vez por linha, não a cada comparação. As 8 opções do "Ordenar por" ficam na constante `ORDENS: &[(&str, &str)]` — **slice** em vez de array `[_; 8]`: não precisa contar quantos são (a lição do `[&str; 9]` do `STATUS`). No template, `o.0` e `o.1` acessam os campos da tupla.
  - Paginação: `total.div_ceil(50)` páginas, `.clamp(1, paginas)` (página 999 vira a última), `.skip(inicio).take(50)` (≈ `[inicio:inicio+50]`).
  - JS (`agendamentos.html`): digitar espera 300 ms parado e chama `buscarAgenda()`, que faz `fetch` da mesma URL com os filtros, pega só o `#resultadoAgenda` da resposta (`DOMParser`, como o `vigiarAgenda`) e troca na tela, sem recarregar (o campo de busca não perde o foco nem as letras digitadas). `history.replaceState` põe os filtros na URL: o F5 mantém. Resposta velha que chega depois de uma nova é descartada (contador `pedidoAgenda`). O cabeçalho da tabela e os botões Anterior/Próxima ficam dentro do bloco trocado, então o clique é tratado por **delegação** (um listener só no `document` + `e.target.closest(...)`).
  - "Limpar" volta para como a página abre (a partir de hoje).
- **O resto do sistema** (medido no servidor, debug): ficha do paciente com mais consultas 0,62 s; Agenda do Dia 0,07 s. Boa parte era o `cargo run` em modo debug: sem otimização também nas **dependências** — inclusive o SQLite, que é C compilado junto. No `Cargo.toml`, `[profile.dev.package."*"] opt-level = 3` compila só as dependências otimizadas (o código do projeto continua sem otimização, então recompilar depois de mexer num `.rs` segue levando ~2 s). Resultado: ficha 0,62 → 0,13 s, Agenda do Dia 0,07 → 0,02 s, Agendamentos 0,036 → 0,009 s. Só a 1ª compilação depois da mudança demorou mais (~2 min), porque recompila todas as dependências uma vez. A ficha ainda faz várias consultas por consulta do histórico (≈ o problema N+1 do Django sem `select_related`/`prefetch_related`), e não há índice em `agendamento.codigo` nem nas chaves estrangeiras; dá para melhorar se ela voltar a pesar.

### 2.52 Reset do fluxo, validação de username, máquina de estados e autoria da receita (21/12/2026)

- **Reset e teste ponta a ponta do banco**: `data/db.sqlite3` foi salvo em `/tmp/db.sqlite3.before_flow_20261221.bak`, limpo mantendo apenas `fernando`, e repovoado pelas rotas HTTP reais (6 usuários de equipe com senha `medflow123`, 3 médicos, 8 pacientes, 11 agendamentos cobrindo os 9 status, 4 triagens, 2 prontuários e 2 receitas).
- **Validação de login (`username`)** ([src/views/auth.rs](src/views/auth.rs)): `validar_username()` rejeita espaços em branco e qualquer caractere fora de `[a-z0-9._-]`, exige 2–64 caracteres e converte para minúsculo antes de checar duplicidade e salvar (≈ `RegexValidator` + `clean_username()` no Django). No `login_submit`, o login passa por `.trim().to_ascii_lowercase()`. No [cadastro.html](templates/auth/cadastro.html) foi adicionado `pattern` correspondente.
- **Máquina de estados de `STATUS`** ([src/models.rs](src/models.rs), [src/views/recepcao.rs](src/views/recepcao.rs)): `transicoes_de()` e `pode_ir_para()` (com teste `cargo test maquina_de_estados_status`) bloqueiam pulos como `Agendado → Atendido` (antes irreversível) e contornos como `Em triagem → Confirmado → Solicitado à Recepção`. Em `agendamentos.html`, o `<select>` mostra apenas `a.proximos_status()`, e o menu `"⋯"` da Agenda do Dia não oferece `Atendido` prematuro.
- **Médico só chama o próximo após `Atendido`**: em `mudar_status()`, mudar para `Solicitado à Recepção` é bloqueado se o mesmo médico já tiver outra consulta do dia em `Solicitado à Recepção` ou `Em Atendimento` (e mudar para `Em Atendimento` bloqueia se já houver outra `Em Atendimento`).
- **Triagem opcional mais limpa**: `Confirmado`/`Na recepção` seguem direto sem exigir triagem; `triagem_submit()` ganhou `acao = "manter"`, e em `triagem.html` os botões ficaram em dois grupos: **Manter na Triagem** + **Liberar p/ médico** (secundários, à esquerda) e **Salvar** (principal, `acao="manter"`, à direita). Na Agenda do Dia, `Editar triagem` só aparece fora do menu `"⋯"` quando já existe triagem ou a consulta está `Em triagem`.
- **Receita impressa só por quem a gerou**: `documento_receita()` agora exige `agendamento.medico.primary_key() == &medico_logado.id` (substituindo o antigo `atende()`, que liberava impressão para qualquer agendamento futuro ou `Faltou`). Em `recepcao.rs`, `pode_imprimir` foi movido para `ConsultaFicha` (por consulta); em `medico.rs`, `MedicoTemplate` ganhou `e_o_medico_do_pep`.

### 2.53 Cadastro da Clínica, chamada opcional, timer de atendimento e painel retrátil na ficha (21/12/2026)

- **Painel retrátil na ficha** ([templates/recepcao/paciente_ficha.html](templates/recepcao/paciente_ficha.html)): detalhes (`Triagem`, `SOAP`, `Receita` e tempo de atendimento) começam recolhidos com botão **Detalhes** por consulta e **Expandir tudo / Recolher tudo** no topo (sem selos extras).
- **Model `Clinica` + migração `m_0012`** (`src/models.rs`, `src/migrations/m_0012_auto_20261222_002557.rs` — bloco falso `remove_model(usuario)` removido): tabela de registro único com `nome`, `cnpj`, `telefone`, `email`, `endereco` e `chamada_ativa: bool`, mais `Clinica::padrao()` enquanto ninguém salva.
- **Tela `/controle/clinica/`** (`src/views/controle.rs`, `templates/controle/clinica.html`, cartão em `controle/painel.html`, área `CONFIGURACOES`): salva os dados reais exibidos no cabeçalho de `templates/medico/receita_imprimir.html` (substituindo o endereço/CNPJ de exemplo) e controla o checkbox **Ativar chamada de pacientes**. Quando há nome salvo (diferente de `"MedFlow"`), `nome_exibicao_clinica()` exibe `{nome} - MedFlow` logo após o logo em `base_painel.html` (cabeçalho e gaveta mobile) e `base_auth.html` (login/cadastro).
- **Esconder chamada (`chamada_ativa = false`)**: `views::clinica_atual()` preenche `Usuario.chamada_ativa` (disponível em todos os templates sem duplicar campo nas structs). Desativada, oculta o link `Chamados` na barra lateral e o alerta em `/recepcao/`, exibe aviso em `/recepcao/chamados/` (sem loop de redirect para usuário só `Chamados`), retorna `{}` em `estado_do_dia` para `CHAMADOS`, e libera na máquina de estados (`transicoes_de_com_chamada`) ir direto de `Na recepção` → `Em Atendimento` (botão **Iniciar Atendimento** no PEP).
- **Tempo de atendimento** (`atendimento_inicio` / `atendimento_fim: Option<NaiveDateTime>` em `Agendamento`): `mudar_status` grava o início ao entrar em `Em Atendimento`, fecha ao marcar `Atendido` e zera se voltar para `Na recepção`. O timer ao vivo (`[data-timer-inicio]`) é atualizado a cada 1 s por `base_painel.html` (sobrevive ao refresh do `vigiarAgenda`); a duração final (`models::formatar_duracao` / `tempo_entre`) aparece na Agenda do Dia, na Fila do PEP e na ficha do paciente (com horários de início e fim nos detalhes).

### 2.54 Telefone obrigatório (`Medico.telefone`) + `telefone2` opcional nas telas (21/12/2026)

- **`Medico.telefone: String` (obrigatório)** e **`Medico.telefone2: Option<String>` (opcional)** (`src/models.rs`, `src/views/auth.rs`, `src/views/controle.rs`): após passar por `m_0013` (`Option<String>`), o dono definiu que o telefone principal do médico é obrigatório e voltou para as telas.
- **Migrações manuais `m_0013` e `m_0014`** (`src/migrations/`):
  - `cot migration make` deu `panic: not yet implemented` ao mudar nulabilidade, e `remove_field` + `add_field` bateu num bug do Cot 0.8 no SQLite (`no such column: ""telefone""`).
  - Solução que funcionou (inclusive em banco novo do zero): `Operation::custom` com **uma única** chamada `ctx.db.raw(...)` contendo os 4 passos (`ADD COLUMN telefone_novo`, `UPDATE ... COALESCE/NULLIF`, `DROP COLUMN telefone`, `RENAME COLUMN telefone_novo TO telefone`). Separar em 4 `raw()` falhava com `duplicate column name` por causa do cache de schema no SQLite/`sqlx`.
- **Telas**: campos **Telefone \*** e **Telefone 2** (com máscara BR e `normalizar_telefone`) adicionados em `templates/controle/_medico.html` (usado em `/cadastro/` e `/controle/acessos/`), populados em `acessos.html` e exibidos em `templates/controle/medicos.html`. `base_painel.html` passou a aplicar máscara também em `input[name="telefone2"]`.

### 2.55 Tempo real com SSE (`GET /recepcao/eventos/`) (21/12/2026)

- **No lugar do polling de 5 s**, o sistema agora empurra atualizações em tempo real via **Server-Sent Events (SSE)** usando apenas o que já estava no `Cargo.lock` (`tokio` com `sync`/`time` e `futures-util` com `alloc`).
- **Comparando com o Django**: em vez de subir Redis + Django Channels, para um servidor de processo único basta um canal `tokio::sync::broadcast` em `src/views.rs` (`OnceLock`, `avisar_agenda()` e `ouvir_agenda()`).
- **Segurança/privacidade**: o evento SSE envia só `data: atualizar` (zero dados de paciente). Quando a aba recebe o aviso, ela consulta `GET /recepcao/estado-do-dia/` com a própria sessão e permissões. O endpoint `/recepcao/eventos/` também exige autenticação (`AGENDA`, `CHAMADOS` ou médico ligado; senão responde `403`).
- **Backend** (`src/views/recepcao.rs`, `src/views/controle.rs`, `src/main.rs`): `eventos_agenda()` usa `cot::Body::streaming` + `futures_util::stream::unfold`, com heartbeat `: ping` a cada 25 s e headers `Content-Type: text/event-stream`, `Cache-Control: no-cache, no-store` e `X-Accel-Buffering: no`. `avisar_agenda()` é chamado ao salvar/editar agendamento, mudar status, salvar triagem, editar paciente ou salvar clínica.
- **Frontend** (`templates/base_painel.html`): `vigiarAgenda()` abre `new EventSource('/recepcao/eventos/')` com debounce de 120 ms, ressincroniza ao reconectar e fecha em `pagehide` (mantendo fallback `setInterval(checar, 5000)` se o navegador não suportar `EventSource`).
- **Medido em `127.0.0.1:8888`**: cabeçalhos em `2,9 ms` e push entregue imediatamente ao concluir o `POST` (`26,7 ms` total).

### 2.56 Paginação de `/recepcao/pacientes/` e medição com 20.000 pacientes (21/12/2026)

- **Paginação no servidor** ([src/views/recepcao.rs](src/views/recepcao.rs), [templates/recepcao/pacientes.html](templates/recepcao/pacientes.html)): mesmo padrão de `/recepcao/agendamentos/` (`POR_PAGINA = 50`).
  - `tela_pacientes_com_filtro()` lê `UrlQuery` (`?q=&ordem=&pagina=`), filtra sem acento por nome, telefone, CPF, convênio e e-mail (e também por CPF/telefone normalizados ou sequência de ≥ 4 dígitos), ordena por `ORDENS_PACIENTES` (`nome:asc`, `nome:desc`, `recentes:desc`), limita `pagina` entre `1` e `paginas` e manda só as 50 linhas da página.
  - No template, `#filtrosPacientes` (`#busca`, `#ordemPacientes`, `Limpar`, `#contadorPacientes`) fica acima e fora da troca (para não perder o foco ao digitar), e a tabela + botões `‹ Anterior` / `Próxima ›` ficam dentro de `#resultadoPacientes` (`data-contador`). `buscarPacientes()` faz `fetch` da mesma URL (debounce de 300 ms na busca), troca só o `#resultadoPacientes` via `DOMParser`, protege contra resposta fora de ordem (`pedidoPacientes`), atualiza a URL com `history.replaceState` e usa delegação de clique para `.sort-btn` e `[data-pagina]`.
- **Medido em `127.0.0.1:8888` (perfil dev, 20.000 pacientes e 4.154 agendamentos)**:
  - `GET /recepcao/pacientes/` (pág. 1 / pág. 2 / clamp pág. 400): `136,5 ms` / `136,4 ms` / `125,2 ms`, `~115 KB` (50 linhas).
  - `?ordem=nome:desc`: `106,3 ms`; `?ordem=recentes:desc`: `72,0 ms` (sem rodar `sem_acento` em todos os nomes).
  - Buscas `?q=` (nome sem acento, CPF sem pontos, dígitos do telefone, e-mail, convênio `Unimed` com 1.968 resultados, inexistente): `105,0 ms` a `123,4 ms`, `53,9–115,1 KB`.
  - Outras telas no mesmo cenário: `GET /recepcao/` `95,1 ms` (`99,2 KB`); `GET /recepcao/agendamentos/` `79,3 ms` (`83,9 KB`, 11 linhas de hoje); `GET /recepcao/agendamentos/?de=` (histórico completo, 4.154 consultas) `353,9 ms` (`104,8 KB`, 50 linhas); `GET /recepcao/estado-do-dia/` `60,0 ms` (`1,2 KB`); `GET /recepcao/buscar-pacientes/?q=joao` `12,8 ms` (voltou `[]` porque o `icontains` do SQLite não ignora acento em `João`).
  - Pontos claros para otimizar se o volume crescer mais: resolvidos em 2.57.

### 2.57 Otimização de queries (sem carregar 20.000 pacientes) e busca sem acento no autocomplete (21/12/2026)

- **Helpers em [src/views/recepcao.rs](src/views/recepcao.rs)**:
  - `pacientes_dos_agendamentos()`: carrega só os pacientes referenciados pelos agendamentos recebidos (`SELECT ... WHERE id IN (?, ...)`, em lotes de 900 para respeitar o limite do SQLite), substituindo `Paciente::objects().all()` em `painel()`, `estado_do_dia()`, `chamados()`, `tela_agendamentos_com_paciente()`, `tela_editar_agendamento()`, `tela_triagem()` e `medico::pep()`.
  - `triagens_dos_agendamentos()`: substitui o `Triagem::objects().all()` e o N+1 de `query!(Agendamento, ...)` em `painel()` por uma única query `WHERE agendamento IN (...)`.
  - `montar_linhas()`: agora usa `HashMap<i64, &Paciente>` / `HashMap<i64, &Medico>` (`O(N)` em vez de `O(N×M)`).
  - **Caminho rápido com `LIMIT`/`OFFSET` no SQLite**: `tela_pacientes_com_filtro()` sem `?q=` (`ORDER BY nome COLLATE NOCASE` ou `id DESC`, `LIMIT 50 OFFSET ?`) e `tela_agendamentos_com_paciente()` sem `?q=`/`?status=` e ordenado por `data_hora`.
  - `sql_sem_acento()` + `escapar_like()` + `buscar_pacientes_sql()`: busca parametrizada via `db.raw_as_with::<Paciente>` que ignora acentos em `nome`/`convenio`, maiúsculas, e pontuação em CPF/telefone (com `ESCAPE '\'` contra `%` e `_`). Só roda os `replace()` de acento quando `q` contém letras (`tem_letra`), e no autocomplete (`LIMIT 10`) omite `ORDER BY` para o SQLite parar nos 10 primeiros resultados.
- **Descoberta importante do Cot 0.8**: `raw_as_with::<T>()` lê as colunas **por posição** (mesma ordem dos campos da `struct` no `models.rs`), e não pelo nome. Por isso `SELECT *` deu erro 500 em `Paciente` (`codigo` foi adicionado depois no fim da tabela SQLite, mas é o 2º campo na struct). Solução: constantes explícitas `COLS_PACIENTE` e `COLS_TRIAGEM`.
- **Antes → depois (20.000 pacientes, 4.154 agendamentos, `127.0.0.1:8888`, perfil dev)**:
  - `GET /recepcao/pacientes/` (pág. 1): `136,5 ms` → `14,2 ms` (**9,6×**)
  - `GET /recepcao/pacientes/?pagina=2`: `136,4 ms` → `13,8 ms` (**9,9×**)
  - `GET /recepcao/pacientes/?ordem=nome:desc`: `106,3 ms` → `12,5 ms` (**8,5×**)
  - `GET /recepcao/pacientes/?ordem=recentes:desc`: `72,0 ms` → `6,5 ms` (**11×**)
  - `GET /recepcao/pacientes/?q=cpf_sem_pontos`: `123,4 ms` → `14,1 ms` (**8,8×**)
  - `GET /recepcao/pacientes/?q=telefone_digitos`: `122,0 ms` → `14,0 ms` (**8,7×**)
  - `GET /recepcao/pacientes/?q=nome_sem_acento` / `email`: `106–114 ms` (sem alocar 20.000 structs em Rust)
  - `GET /recepcao/`: `95,1 ms` → `2,8 ms` (**34×**)
  - `GET /recepcao/agendamentos/` (hoje): `79,3 ms` → `3,5 ms` (**22,7×**)
  - `GET /recepcao/agendamentos/?de=` (histórico completo, 4.154 consultas): `353,9 ms` → `5,2 ms` (**68×**)
  - `GET /recepcao/estado-do-dia/`: `60,0 ms` → `3,2 ms` (**18,8×**)
  - `GET /recepcao/buscar-pacientes/?q=joao`: `[]` → **10 resultados com `João`** em `11,4 ms`
  - `GET /recepcao/buscar-pacientes/?q=cpf_dig` / `tel_dig`: `20,6 ms` / `14,5 ms`
  - `GET /recepcao/chamados/` `1,9 ms`, `/recepcao/agendamentos/{cod}/` `3,0 ms`, `triagem/` `3,6 ms`, `/medico/` `6,9 ms`.

### 2.58 Nova identidade visual do Brandbook MedFlow (21/12/2026)

- Aplicado o layout e a paleta oficial do **Brandbook MedFlow** apenas em assets SVG/PNG/ICO e templates (sem alterar `src/*.rs`, preservando todas as rotas, formulários, modais e scripts):
  - **Logotipos e favicons em `static/img/`**: `medflow-logo.svg` e `medflow-logo-dark.svg` trocados pelo vetor oficial enviado; `icon.svg`, `medflow-icon.svg` e `favicon.svg` atualizados com o símbolo isolado da dupla hélice (centralizado em `viewBox` quadrado, fundo transparente); gerados também `favicon.ico` (16/32/48px), `favicon.png` (64px), `medflow-icon.png` (512px) e `medflow-logo.png`/`medflow-logo-dark.png` (1024×572px) com fundo transparente a partir do SVG oficial.
  - **Paleta e tipografia (`base_painel.html`, `base_auth.html`, `paciente/painel.html`)**: fontes **Outfit** (títulos), **Inter** (UI) e **JetBrains Mono** (horários/CRM/CID); tokens `med.*` (`#208AA6` Petrol Blue, `#61ABBC` Ocean Teal, `#28DDC3` Mint Pulse, `#061821` Deep Abyss, `#0B2532` Med Deep, `#F1F7F9` Clinical Ice) e escala `brand.*` remapeada para o azul petróleo, propagando automaticamente para todas as telas internas.
  - **Menu lateral e cabeçalho (`base_painel.html`)**: barra lateral em **Deep Abyss (`#061821`)** com destaque ativo em Petrol + Mint Pulse (`marcarAbaAtiva()`), faixa gradiente no topo do cabeçalho, fundo claro `#F4F8FA`, modo escuro com degradê liso (`#041219` → `#061821` → `#0D3242`) e superfícies dark harmonizadas em `#0B2532`.
  - **Login/Cadastro (`base_auth.html`, `auth/login.html`, `auth/cadastro.html`)**: grade sutil apenas no modo claro (`.behance-grid`), degradê liso na paleta no modo escuro (`#041219` → `#08222F` → `#0F3B4D`), logotipo oficial em destaque, barra gradiente superior no cartão e botão de alternar tema.
  - **Receituário A4 (`medico/receita_imprimir.html`)**: faixa gradiente superior, logotipo oficial, marca d'água sutil do símbolo, caixa do paciente em Clinical Ice, borda lateral Mint Pulse nos medicamentos e barra de ações em Deep Abyss.

### 2.59 Barra lateral clara no tema claro e aba Semana na Recepção (22/12/2026)

- **Barra lateral no tema claro** ([templates/base_painel.html](templates/base_painel.html)): ajustada para fundo branco (`bg-white`), divisórias/ícones em `med-ice`/`med-petrol`, logo clara na gaveta mobile (`dark:hidden`/`hidden dark:block`) e item ativo em `bg-med-ice` + `bg-med-petrol` — preservando **Deep Abyss (`dark:bg-med-abyss`)** no tema escuro.
- **Nova aba Semana na div de Consultas da Recepção** ([src/main.rs](src/main.rs), [src/views/recepcao.rs](src/views/recepcao.rs), [templates/recepcao/painel.html](templates/recepcao/painel.html)):
  - Endpoint `GET /recepcao/agenda-semana/?inicio=AAAA-MM-DD`: ajusta a data para a segunda-feira da semana, busca `[segunda, segunda+7d)`, ignora cancelados, usa `pacientes_dos_agendamentos()` (sem carregar 20.000 pacientes), retorna `403` sem permissão (`AGENDA`) e `Cache-Control: no-store`.
  - Grade semanal no template (abas **Lista** / **Semana**, salva em `sessionStorage` para sobreviver ao SSE): colunas `Seg`–`Dom` com cabeçalho sticky e destaque no dia atual, fins de semana em tom suave, régua de 15 em 15 min (`07:00–21:00`, expande se houver consulta fora), linha rosa da hora atual no dia de hoje (atualiza a cada 60 s), blocos coloridos por médico (dias passados suavizados), até 2 consultas lado a lado em sobreposição com pílula **`+N`** para excedentes, filtro por médico, legenda e modal `#modalConsultaSemana` (em `fora_conteudo`) com links **Ficha**, **Editar** e **Triagem** — tudo montado com `textContent`.
  - Medido em `127.0.0.1:8888`: semana atual (`10` consultas) em **`8,1 ms`**; semana cheia (`14/12`, `69` consultas) em **`32,2 ms`**.

### 2.60 Configuração geral da agenda: tempo padrão e dias de atendimento (22/12/2026)

- **Model `Clinica` + migração `m_0015_clinica_agenda_config.rs`** ([src/models.rs](src/models.rs), [src/migrations.rs](src/migrations.rs)): adicionados `duracao_padrao: Option<i32>` (`None` → `30` min; aceita `5..=240`) e `dias_atendimento: Option<String>` (`None` → `"1,2,3,4,5"` Seg–Sex, ISO `1..=7`), com helpers `tempo_atendimento_min()`, `dias_ativos()`, `dias_ativos_csv()`, `atende_iso()` e `atende_no_dia()` (teste `config_agenda_clinica`, 6/6 passando).
- **Propagação sem query extra**: `Usuario` ([src/views.rs](src/views.rs), [src/views/auth.rs](src/views/auth.rs)) agora carrega `duracao_padrao` e `dias_atendimento` da mesma leitura de `clinica_salva(db)`.
- **Tela `/controle/clinica/`** ([src/views/controle.rs](src/views/controle.rs), [templates/controle/clinica.html](templates/controle/clinica.html)): campo **Tempo de atendimento padrão (minutos)** com atalhos (`15`, `20`, `30`, `45`, `60 min`) e seletor **Dias de atendimento** (`Seg`–`Dom`, exige pelo menos 1 dia).
- **Regras no backend** ([src/views/recepcao.rs](src/views/recepcao.rs)): `agendamentos_submit()` recusa dias sem atendimento (`DIA_FECHADO`), usa `clinica.tempo_atendimento_min()` no `horario_ocupado()` e grava `duracao: Some(duracao)` (consultas antigas preservam a duração gravada). `editar_agendamento_submit()` também barra mover para dia fechado quando a data muda.
- **Calendários**: [\_calendario_medico.html](templates/recepcao/_calendario_medico.html) usa `data-passo` e `data-dias` (desabilita dias fechados no mês e avisa se digitado à mão); a aba **Semana** ([painel.html](templates/recepcao/painel.html)) sombreia os dias sem atendimento conforme a configuração e mostra a duração padrão na legenda.
- **Verificado** em `127.0.0.1:8888` (backup prévio em `/tmp/db.sqlite3.before_m0015.bak`): migração aplicada em `projeto_piloto__clinica`, domingo recusado (`DIA_FECHADO`), troca temporária para `45 min` e `Seg–Qua` recusou quinta e gravou `duracao = 45` na segunda.

### 2.61 Página própria `/controle/agenda/` e valor da consulta por médico (22/12/2026)

- **Configuração da Agenda separada** ([src/main.rs](src/main.rs), [src/views/controle.rs](src/views/controle.rs), [templates/controle/agenda.html](templates/controle/agenda.html), [templates/controle/clinica.html](templates/controle/clinica.html), [templates/controle/painel.html](templates/controle/painel.html)): `/controle/clinica/` voltou a ter só dados da clínica + chamada, e `/controle/agenda/` ganhou cartão próprio em **Configurações** (`duracao_padrao` e `dias_atendimento`). Salvar uma tela não sobrescreve os campos da outra.
- **Valor da consulta por médico + migração `m_0016_medico_valor_consulta.rs`** ([src/models.rs](src/models.rs), [src/migrations.rs](src/migrations.rs)): novo campo `Medico.valor_consulta_centavos: Option<i64>` (inteiro em centavos, evitando erro de ponto flutuante). Helpers `parse_valor_reais()` (aceita `"250"`, `"250,50"`, `"250.5"`, `"R$ 1.250,90"`), `formatar_centavos_reais()`, `valor_consulta_formatado()` e `valor_consulta_input()` (teste `valor_consulta_reais`, **7/7** passando).
- **Telas**: campo opcional **Valor da consulta (R$)** em [\_medico.html](templates/controle/_medico.html) (usado em `/cadastro/` e `/controle/acessos/`), preenchimento no modal de [acessos.html](templates/controle/acessos.html) e coluna **Consulta** em [medicos.html](templates/controle/medicos.html).
- **Verificado** em `127.0.0.1:8888` (backup em `/tmp/db.sqlite3.before_m0016.bak`): `m_0016` aplicada em `projeto_piloto__medico`, não-Admin barrado em `/controle/agenda/` e zero avisos no build.

### 2.62 Edição do médico exclusiva em `/controle/medicos/` (22/12/2026)

- **Centralizado em `/controle/medicos/`** ([src/main.rs](src/main.rs), [src/views/controle.rs](src/views/controle.rs), [templates/controle/medicos.html](templates/controle/medicos.html)): adicionados `MedicoEditarForm`, `medicos_submit` (`POST /controle/medicos/`) e modal `#modalMedico` para editar `nome`, `crm` (único, excluindo o próprio médico), `especialidade`, `telefone` (obrigatório), `telefone2` (opcional) e `valor_consulta` (R$, via `parse_valor_reais()`). Ao salvar, mantém `Perfil.nome` sincronizado se houver login ligado e chama `avisar_agenda()`.
- **`/controle/acessos/` não edita mais dados médicos** ([src/views/controle.rs](src/views/controle.rs), [templates/controle/acessos.html](templates/controle/acessos.html)): removidos os campos médicos de `AcessoForm`, o include `_medico.html` do modal de Usuários e a lógica de mutação de `Medico` em `acessos_submit()`. Para logins já ligados a médico, o modal exibe apenas um aviso com link para `/controle/medicos/` (a função `"Médico"` continua preservada automaticamente por `gravar_funcoes()`). `/cadastro/` continua usando `_medico.html` só para a criação inicial do médico junto com o login.
- Links de texto em [agenda.html](templates/controle/agenda.html) e [controle/painel.html](templates/controle/painel.html) atualizados para apontar para `/controle/medicos/`.

### 2.63 Aba Calendário redesenhada no estilo `sistemasg_white` (Dia / Semana / Mês) (22/12/2026)

- **Endpoint `/recepcao/agenda-semana/`** ([src/views/recepcao.rs](src/views/recepcao.rs)): agora aceita `?inicio=AAAA-MM-DD&fim=AAAA-MM-DD` (limitado a 45 dias por chamada), atendendo as visões **Dia**, **Semana** e **Mês** com o mesmo `pacientes_dos_agendamentos()`.
- **Template [recepcao/painel.html](templates/recepcao/painel.html)** (adaptando o visual limpo de `~/repositorios/sistemasg_white/agenda` ao Brandbook MedFlow, sem `innerHTML`):
  - Barra superior com **Hoje**, setas `‹`/`›`, título do período, filtro por médico e seletor **`Dia | Semana | Mês`** (salvo em `sessionStorage`, sobrevive ao SSE).
  - **Dia e Semana**: grade horária limpa (`60px/h` = `1px/min`, `08:00–19:00` expansível), cabeçalho sticky com badge circular no dia atual, dias fechados (`Configurações → Agenda`) sombreados, cards translúcidos com borda esquerda colorida de `4px` (verde com `✓` e opacidade suave para `Atendido`, laranja para `Em Atendimento`), linha discreta da hora atual e agrupamento lateral com `+N`.
  - **Mês**: células `SEG`–`DOM` com até 3 pílulas `HH:MM Paciente` e `+N mais`, clique no número do dia abre a visão **Dia**.
  - **Modal `#modalConsultaSemana`**: exibe detalhes + **ação rápida de status** (POST direto em `/recepcao/agendamentos/{codigo}/status/`), além de **Ficha**, **Editar** e **Triagem**.
- **Medido em `127.0.0.1:8888`**: **Dia** (`2` itens) `6,0 ms`; **Semana** (`10` itens) `6,8 ms`; **Mês** (`220` itens) `19,9 ms`; **clamp 45 dias** (`485` itens) `39,2 ms`.

### 2.64 Convênios em `/controle/convenios/` (22/12/2026)

- **Model `Convenio` + migração `m_0017_convenio.rs`** ([src/models.rs](src/models.rs), [src/migrations.rs](src/migrations.rs)): campos `id`, `codigo` (UUID v4), `nome: String` e `codigo_ans: Option<String>` (opcional, apenas dígitos).
- **Rotas e views** ([src/main.rs](src/main.rs), [src/views/controle.rs](src/views/controle.rs), área `CONFIGURACOES`): `GET/POST /controle/convenios/` (lista ordenada com `sem_acento()`, cria ou edita no mesmo POST usando `codigo` opcional, valida nome obrigatório/único sem acento e `codigo_ans` numérico até 20 dígitos) e `POST /controle/convenios/{codigo}/excluir/` (exclusão por UUID).
- **Telas**: [convenios.html](templates/controle/convenios.html) (tabela + modais `#modalConvenio` e `#modalExcluirConvenio`) e cartão **Convênios** em [controle/painel.html](templates/controle/painel.html).

### 2.65 Modal de check-in com resumo do atendimento e cobrança da consulta (22/12/2026)

- **Model `Pagamento` + migração `m_0018_pagamento.rs`** ([src/models.rs](src/models.rs), [src/migrations.rs](src/migrations.rs)): uma cobrança por `Agendamento` (base para o futuro módulo `/financeiro/`), com `modalidade` (`Particular` / `Convênio`), `convenio`, `valor_centavos: i64`, `forma_pagamento` (`Pix`, `Cartão de Crédito`, `Cartão de Débito`, `Dinheiro`, `Convênio`), `status` (`Pago` / `Pendente`), `pago_em`, `registrado_por` e `registrado_em`. Adicionado `Clone` em `Agendamento`.
- **Rota `POST /recepcao/agendamentos/{codigo}/checkin/`** ([src/main.rs](src/main.rs), [src/views/recepcao.rs](src/views/recepcao.rs)): valida área `AGENDA`, máquina de estados (`→ Na recepção`), modalidade, convênio obrigatório quando `Convênio`, valor via `parse_valor_reais()`, forma de pagamento quando `Pago` e `valor > 0`; grava/atualiza `Pagamento`, muda status para `Na recepção` e dispara `avisar_agenda()`.
- **UI em [recepcao/painel.html](templates/recepcao/painel.html)**: clicar em **Check-in** (tanto na **Lista** quanto no modal da aba **Calendário**) abre `#modalCheckin` (em `fora_conteudo`) com resumo do atendimento (paciente, horário, médico, observação) + formulário de cobrança pré-preenchido (se o paciente tem convênio ≠ Particular, abre como `Convênio`/`Pendente`; caso contrário, `Particular`/`Pago` com o valor do médico). Usa `<datalist>` com os convênios de `/controle/convenios/`. A coluna **Status** da Lista mostra a pílula do pagamento (`Pago • R$ 250,00`, `Pendente • ...` ou `Convênio`).
- **Verificado** em `127.0.0.1:8888` (backup em `/tmp/db.sqlite3.before_m0018.bak`): `m_0018` aplicada e check-in `Particular / 250,00 / Pix / Pago` gravado com status alterado para `Na recepção` (registro e status restaurados ao final).

### 2.66 `chamada_ativa = false` apenas oculta o item Chamados na barra lateral (22/12/2026)

- **Ajuste de escopo**: desmarcar `chamada_ativa` em `/controle/clinica/` agora **só oculta o link `Chamados` na barra lateral** (`base_painel.html`), mantendo intacto todo o fluxo de chamada:
  - [src/models.rs](src/models.rs) e [src/views/recepcao.rs](src/views/recepcao.rs): `transicoes_de()` / `pode_ir_para()` sempre seguem `Na recepção → Solicitado à Recepção → Em Atendimento → Atendido`; removidos os bloqueios por `!u.chamada_ativa` em `estado_do_dia()` e `chamados()`.
  - [medico/painel.html](templates/medico/painel.html), [recepcao/painel.html](templates/recepcao/painel.html), [recepcao/chamados.html](templates/recepcao/chamados.html) e [agendamentos.html](templates/recepcao/agendamentos.html): botão **Solicitar Próximo**, alertas `_chamado.html`, tela `/recepcao/chamados/` e `<select>` de status funcionam normalmente mesmo com `chamada_ativa = 0`.
  - [controle/clinica.html](templates/controle/clinica.html): rótulo e descrição do checkbox atualizados (*"Exibir tela de Chamados no menu lateral"*).

### 2.67 Diferenciação visual das tabelas da Recepção, Agendamentos e Pacientes (22/12/2026)

- Refinamento visual apenas nos templates (sem alterar `src/*.rs`) de [recepcao/painel.html](templates/recepcao/painel.html) (preservando integralmente a nova aba **Calendário**, `#modalConsultaSemana` e `#modalCheckin`), [recepcao/_status.html](templates/recepcao/_status.html), [recepcao/agendamentos.html](templates/recepcao/agendamentos.html) e [recepcao/pacientes.html](templates/recepcao/pacientes.html):
  - Cabeçalhos de tela em degradê **Deep Abyss → Petrol** com CTA principal em **Mint Pulse**; KPIs da Recepção com borda superior colorida na paleta da marca.
  - Tabelas com cabeçalhos diferenciados (ícones individuais, divisórias sutis e `border-b-2` na paleta `Petrol` / `Ocean` / `Mint`), tonalidades alternadas por coluna, pílulas `JetBrains Mono` (horários/datas/CPF), tags de especialidade (`Ocean`) e convênio (`Particular` em Mint Pulse vs convênios em Ice/Ocean), faixa lateral por status (`border-l-4`) e `lucide.createIcons()` após a troca parcial de `#resultadoAgenda`.

### 2.68 Novo logotipo EIXO CLIN (SVG + favicons transparentes) (22/12/2026)

- Substituição dos arquivos estáticos de marca em `static/img/` (mantendo os mesmos nomes registrados em `cot::static_files!` sem alterar `src/*.rs`):
  - **Logotipo principal**: [medflow-logo.svg](static/img/medflow-logo.svg), [medflow-logo-dark.svg](static/img/medflow-logo-dark.svg), [medflow-logo.png](static/img/medflow-logo.png) e [medflow-logo-dark.png](static/img/medflow-logo-dark.png) atualizados com o novo vetor **EIXO CLIN** (`viewBox="0 0 384.18 248.66"`, PNG `1024×663` transparente).
  - **Símbolo e favicons**: [icon.svg](static/img/icon.svg), [medflow-icon.svg](static/img/medflow-icon.svg), [favicon.svg](static/img/favicon.svg), [favicon.png](static/img/favicon.png) (`64×64`), [favicon.ico](static/img/favicon.ico) (`16/32/48px`) e [medflow-icon.png](static/img/medflow-icon.png) (`512×512`) regenerados com o novo símbolo centralizado e fundo transparente.
- Atualização de cache-busting (`?v=6`), `alt="Eixo Clin"` e textos visíveis de marca (`<title>`, rodapés e cabeçalhos) de `"MedFlow"` para `"Eixo Clin"` nos templates [base_auth.html](templates/base_auth.html), [base_painel.html](templates/base_painel.html), [medico/receita_imprimir.html](templates/medico/receita_imprimir.html) e [paciente/painel.html](templates/paciente/painel.html) (mantendo chaves internas de `localStorage` e nomes dos arquivos em `static/img/`).

### 2.69 Textos de marca voltados para `MedFlow` (22/12/2026)

- Todas as 15 ocorrências textuais de `"Eixo Clin"` (`<title>`, `alt`, cabeçalhos e rodapés) nos 4 templates ([base_auth.html](templates/base_auth.html), [base_painel.html](templates/base_painel.html), [medico/receita_imprimir.html](templates/medico/receita_imprimir.html) e [paciente/painel.html](templates/paciente/painel.html)) foram trocadas de volta para `"MedFlow"`. (Os arquivos de imagem em `static/img/` continuam com a arte de `2.68` até serem revertidos/trocados.)

### 2.70 "Criar acesso" virou modal na tela Usuários (23/12/2026)

- [controle/acessos.html](templates/controle/acessos.html): botão **Criar acesso** no cabeçalho abre `<dialog id="modalCriar">` com o mesmo form do `/cadastro/` (login, nome, senha, funções via `_funcoes.html` e dados do médico via `_medico.html`). O form **continua postando em `/cadastro/`**, então o Rust não mudou.
- Abrir por link: `/controle/acessos/#novo` abre o modal sozinho (`initView` olha o `location.hash`). O cartão "Criar acesso" das Configurações e o link em Médicos apontam para ele.
- Mesmo padrão do editar paciente: a página `auth/cadastro.html` só aparece quando o POST dá erro (ela mostra a mensagem); o link dela agora volta para Usuários.
- ≈ Django: é como deixar o `CreateView` com `template_name` próprio para erros, e renderizar o form dentro de um modal de outra página (`{% include %}` do form).
- Depois: o cartão "Criar acesso" foi retirado das Configurações (`/controle/`); o caminho agora é Configurações → Usuários → Criar acesso.
- Pendente (Rust, para o dono): depois de criar, `cadastro_submit` ainda faz `Redirect::new("/controle/")`; trocar para `"/controle/acessos/"` para voltar à lista.

### 2.71 Nome do paciente sem link nas tabelas da Agenda do Dia e de Agendamentos (23/12/2026)

- [recepcao/painel.html](templates/recepcao/painel.html) (ia para `/recepcao/pacientes/{codigo}/`, a edição) e [recepcao/agendamentos.html](templates/recepcao/agendamentos.html) (ia para a ficha): o `<a>` do nome virou `<span>`, texto simples. No modal do Calendário (`abrirModalConsultaSemana()`, no JS do mesmo `painel.html`) o nome também virou `<span>`; a ficha continua pelo botão **Ficha** do modal e pela lista de Pacientes.

### 2.72 Cor de cada médico no calendário (23/12/2026)

- **Model** ([models.rs](src/models.rs)): `Medico.cor: Option<String>` ≈ `cor = models.CharField(max_length=7, null=True, blank=True)`. É `Option` porque a tabela já tinha linhas (o SQLite recusa `ADD COLUMN NOT NULL` sem default). `None` = cor automática (a paleta de antes).
- **Validação** `validar_cor()` ≈ `clean_cor()`: só aceita `#rrggbb` e devolve em minúsculo; qualquer outra coisa vira `None`. Usa `Option::then_some` (`ok.then_some(t)` = `t if ok else None`). Teste: `cargo test cor_do_medico`.
- **Migração** `m_0019_medico_cor` (`cot migration make`, apagado o `remove_model` falso de `projeto_piloto__usuario` e renomeado o arquivo de `m_0019_auto_...` para um nome legível, também em `src/migrations.rs`).
- **Form/view** ([controle.rs](src/views/controle.rs)): `MedicoEditarForm.cor: Option<String>` e `medico.cor = dados.cor.as_deref().and_then(validar_cor);` em `medicos_submit`. `and_then` ≈ "se tem valor, aplica a função que também pode dar None". No cadastro (`auth.rs`) o médico novo nasce com `cor: None`.
- **Tela Médicos** ([controle/medicos.html](templates/controle/medicos.html)): `<input type="color">` nativo (sem biblioteca) + checkbox **Automática**. Campo `disabled` não é enviado pelo navegador, então marcar "Automática" grava `None`. A lista mostra um quadradinho com a cor ao lado do nome.
- **Calendário** ([recepcao/painel.html](templates/recepcao/painel.html)): cada `<option>` do filtro de médicos leva `data-cor`; `carregarMapaMedicosSemana()` guarda em `CORES_ESCOLHIDAS_SEMANA` e `corDoMedico()` usa essa cor antes da paleta (borda/fundo dos blocos e a legenda). Status Atendido/Em Atendimento/Faltou continuam com as cores fixas de status.

### 2.73 Banco populado para testes (23/12/2026)

- Script Python (fora do projeto, direto no SQLite, sem passar pelo Rust) acrescentou dados de **23/11/2026 a 23/01/2027**: 5 médicos novos com login (`dra.ana`, `dr.rafael`, `dra.juliana`, `dr.paulo`, `dra.carla`, senha `medflow123`) + recepcionista `recepcao`, 5 convênios, 400 pacientes (CPF válido, telefone padronizado) e 1.935 consultas.
- Consultas passadas: ~85% **Atendido** (com `atendimento_inicio`/`fim`, `Pagamento` do check-in, `Prontuario` SOAP com CID, receitas e ~70% com `Triagem`), resto Faltou/Cancelado. Futuras: Agendado, e Confirmado na próxima semana. Nenhum médico tem dois pacientes no mesmo horário.
- Particular paga o `valor_consulta_centavos` do médico (90% Pago); convênio grava `modalidade = "Convênio"`, quase sempre R$ 0 e Pendente (a receber do convênio).
- A senha foi gravada com o mesmo hash do Cot (`argon2id`, crate `password-auth`), por isso o login funciona. ≈ Django: é como um `manage.py loaddata`/script de seed, mas escrevendo nas tabelas.
- Backup de antes: `data/backup-2026-12-23.sqlite3` (para voltar: pare o servidor e copie por cima de `data/db.sqlite3`).

### 2.74 "Minha agenda" do médico no PEP (23/12/2026)

- **Rust (escrito pelo dono)** em [medico.rs](src/views/medico.rs): structs `DiaAgenda { data, consultas }` e `AgendaSemana { dias, hoje, anterior, proxima }` (≈ montar o `context` com `{% regroup %}` pronto) e campo `agenda: Option<AgendaSemana>` no `MedicoTemplate` (`None` na tela de escolher médico).
- A `pep` passou a receber `UrlQuery(params): UrlQuery<HashMap<String, String>>` (≈ `request.GET`): `?semana=` vira `NaiveDate` com `parse_from_str(...).ok()` e `.unwrap_or(hoje)` (data inválida = semana atual). A segunda-feira sai de `base.weekday().num_days_from_monday()` (precisa de `use chrono::Datelike;`, um *trait*: sem ele o método não existe).
- `(0..7).map(...).map(...).filter(...).collect()` ≈ list comprehension; `.cloned()` porque `iter()` entrega referências.
- Erros do caminho: **import duplicado** (`E0252`, Rust não deixa declarar o mesmo nome duas vezes no módulo) e o atalho de campo `MedicoTemplate { com_receita, agenda }` = `com_receita: com_receita` (≈ `dict(com_receita=com_receita)`). Todo `MedicoTemplate { ... }` precisa de todos os campos, por isso o `agenda: None` na `painel`.
- **Template** [medico/painel.html](templates/medico/painel.html): seção `#agenda` com um cartão por dia (hoje destacado), hora + paciente + selo `recepcao/_status.html`, canceladas riscadas, e navegação ‹ Hoje › por link (`?semana=...#agenda`). A atualização automática (SSE) busca `location.href`, então mantém a semana escolhida.
- Depois virou **modal** (`<dialog id="modalAgenda">`) aberto pelo item **Minha agenda** no menu lateral ([base_painel.html](templates/base_painel.html), só `usuario.e_medico()`): no PEP o `onclick` abre o modal (`return false` cancela o link); em outra página o link vai para `/medico/#agenda`, o redirect para `/medico/{codigo}/` mantém o `#agenda` e o `initView` abre o modal. As setas ‹ › recarregam com `?semana=...#agenda` e o modal reabre; ao fechar, o `onclose` tira o `#agenda` da URL (`history.replaceState`) para a atualização automática não reabrir.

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
| `ForeignKey<T>` | `models.ForeignKey(T)` | `Agendamento.paciente` |
| `#[derive(Debug)]` | `__repr__` (em Rust precisa pedir) | `Paciente`, `Medico` |
| `\|x\| expressão` (closure) | `lambda x: expressão` | `let conta = |status: &str| ...` na `painel` de `recepcao.rs` |
| `.iter().find(...)` / `.any(...)` | `next(... for ...)` / `any(...)` | procurar nome / checar horário ocupado |
| `.map(...).collect()` | list comprehension | montar as `LinhaAgenda` |
| `const X: [&str; 5] = [...]` | constante / `choices` | `STATUS` em `models.rs` |
| `match x { Padrão if condição => ... , _ => ... }` | `match/case` com guarda `if` | `mudar_status` |
| `impl Tipo { pub fn x(&self) ... }` | métodos da classe (`def x(self)`) | `Agendamento::fim()` |
| `(5..=480).contains(&x)` | `5 <= x <= 480` | validar a duração |
| `#[derive(Clone)]` / `.clone()` | `copy.copy()` | cada `LinhaAgenda` leva uma cópia do paciente |
| `.filter_map(\|x\| ...?...)` | `[f(x) for x in xs if f(x)]` | `montar_linhas` |
| `valor?` numa função que devolve `Option` | `if valor is None: return None` | `self.nascimento?` em `Paciente::idade()` |
| `match (a, b) { (Some(x), None) => ... }` | `if/elif` olhando duas variáveis juntas | `acessos_submit` (médico atual × médico do CRM) |
| `#[cfg(test)] mod testes` + `assert_eq!` | `tests.py` + `assertEqual` | `calcula_idade`, `padroniza_telefone`, `confere_cpf` em `models.rs` (`cargo test`) |
| `Result<T, E>` (`Ok(..)` / `Err(..)`) | devolver valor ou levantar exceção (`ValidationError`) | `normalizar_cpf` |
| `opcao.map(f).transpose()` | `None if x is None else f(x)` (erro sobe) | CPF opcional em `pacientes_submit` |
| `lista.retain(\|a\| ...)` | `lista[:] = [a for a in lista if ...]` | `chamados` |
| `.first()` / `.iter().skip(1)` | `l[0] if l else None` / `l[1:]` | `recepcao/chamados.html` |
| `cond.then_some(x)` | `x if cond else None` | `validar_cor` |
| `opcao.as_deref().and_then(f)` | `f(x) if x is not None else None` (e `f` também pode dar `None`) | `medico.cor` em `medicos_submit` |
| `use chrono::Datelike;` (importar um *trait*) | sem equivalente: o método `.weekday()` só existe com o trait no escopo | agenda do médico (`pep`) |
| `UrlQuery(params): UrlQuery<HashMap<String, String>>` | `request.GET` | `?semana=` na `pep` |
| `Struct { campo }` (atalho) | `dict(campo=campo)` | `MedicoTemplate { com_receita, agenda }` |
| `i64` em centavos | `DecimalField(decimal_places=2)` | `valor_consulta_centavos`, `Pagamento.valor_centavos` |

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
| `mismatched types ... expected String, found &str` **dentro do `cot-0.8.0`** (`common_types.rs`) | o `Cargo.lock` foi atualizado e trouxe `email_address 0.2.10`, que quebra o Cot 0.8 | `cargo update -p email_address --precise 0.2.9`. Erro em código de biblioteca = versão de dependência, não o seu código |
| `X doesn't implement Debug` apontando para `src/migrations/...` | model com `ForeignKey<X>`: a migração usa `#[derive(Debug)]`, que exige que `X` também seja `Debug` | `#[derive(Debug)]` abaixo do `#[model]` de `X` |
| `no such table: projeto_piloto__usuario` ao subir | limitação do `cot migration make` 0.8: não vê que a m_0002 já apagou o antigo `Usuario` e põe `remove_model(...usuario)` em **toda** migração nova | **Depois de todo `make`**, apagar o bloco `remove_model()` do `usuario` na migração nova. Se ela só tiver isso, apagar o arquivo e as 2 linhas dela em `src/migrations.rs` |
| `command not found: cot` | o `cot` é um programa à parte (≈ o `django-admin`), não vem com a dependência do `Cargo.toml` | `cargo install cot-cli --version 0.8.0 --locked` (mesma versão do framework; instala em `~/.cargo/bin`) |

Para matar servidores pausados: `jobs` e `kill %1`, ou `kill -9 <pid>`.

---

## 5. Ambiente

- Rodar: `cargo run` (porta 8000). Testar em outra porta: `cargo run -- -l 8888`.
- Os templates são **compilados para dentro do executável** (Askama), então qualquer mudança em `.html` ou `.rs` pede recompilar e reiniciar. A vantagem é que um erro de template aparece na compilação, e não para o usuário.
- Live reload: `bacon serve` (bacon do Rust em `~/.cargo/bin`, que vem antes do `/usr/bin/bacon` Ruby no PATH). Ele reinicia o servidor a cada arquivo salvo; se o servidor cair por erro de banco e o banco for corrigido por fora, `touch src/main.rs` faz ele subir de novo.

---

## 6. Próximos passos sugeridos

1. ~~**CPF do Carlos Alberto** (`123.456.789-00`)~~: não se aplica mais após o reset do banco em 2.43 (Carlos Alberto foi removido; desde 2.73 o banco tem 402 pacientes com CPFs válidos).
2. **Lista de espera** do WhatsApp na Agenda do Dia (o cartão está desativado no template).
3. **Receita num POST só** (≈ formset) em vez de um `fetch` por remédio.
4. **Ficha mais rápida**: buscar SOAP e receitas de todas as consultas numa query (hoje são algumas por consulta).
5. ~~Atualizar endereço, telefone e CNPJ de exemplo no cabeçalho de `templates/medico/receita_imprimir.html`~~: resolvido em 2.53 com o cadastro da clínica (`/controle/clinica/`).
6. ~~**Telefone do médico**~~: resolvido em 2.54 (`Medico.telefone: String` obrigatório e `telefone2: Option<String>` opcional, de volta nas telas de cadastro/edição/lista, migrações `m_0013`/`m_0014`).
7. **Financeiro**: rota, permissão e tela já existem (2.34) e o pagamento por consulta já é gravado no check-in (model `Pagamento`, `m_0018`); faltam despesas e repasse ao médico, e ligar os cartões aos dados (recebido por médico sai com JOIN `pagamento → agendamento → medico`, sem coluna nova: decisão de 23/12).
8. **Adendo ao SOAP**: hoje, depois de "Atendido", SOAP e receita travam e não há como corrigir um erro; um adendo (texto novo com data, sem apagar o antigo) resolveria.
9. ~~**Tempo real de verdade**~~: feito em 2.55 com SSE (`/recepcao/eventos/` via `tokio::sync::broadcast` + `EventSource`).
10. ~~**Máscara no formulário**~~: feito em 2.40 (`base_painel.html`, `pacientes.html`, `_form_paciente_editar.html`).
11. ~~**Retirar "Atendendo como" do painel do médico**~~: feito em 2.40 (`templates/medico/painel.html`).
12. ~~**Ordenar a pesquisa de atendimentos**~~: feito busca, filtro e ordenação no navegador em 2.40 (`templates/recepcao/agendamentos.html`). Se quiser ajustar para algum critério específico do `sistemasg_white`, basta informar o critério.
13. ~~**Paginação em `/recepcao/pacientes/`**~~: feito em 2.56 (50 por página no servidor, busca `?q=`, ordem `?ordem=`, troca de `#resultadoPacientes` sem reload; medido com 20.000 pacientes em `~72–136 ms`, `~115 KB`).
14. ~~**Cadastro da Clínica**~~: feito em 2.53 (`/controle/clinica/`).
15. ~~**Esconder Chamada**~~: feito em 2.53 (checkbox em `/controle/clinica/`).
16. **Chat dentro do sistema**: descartado por enquanto (decisão do dono em 21/12).
17. ~~**Adicionar Tempo de atendimento**~~: feito em 2.53 (timer ao vivo + duração salva no histórico da ficha).
18. **Voltar para Usuários depois de "Criar acesso"**: em `cadastro_submit` ([auth.rs](src/views/auth.rs)) trocar `Redirect::new("/controle/")` por `Redirect::new("/controle/acessos/")` (ver 2.70).
19. ~~**Cor do médico no calendário**~~: feito em 2.72.
20. ~~**Agenda do médico**~~: feito em 2.74 (modal "Minha agenda" no menu lateral).
