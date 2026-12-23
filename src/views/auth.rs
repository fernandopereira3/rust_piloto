use cot::Template;
use cot::auth::Auth;
use cot::auth::db::{DatabaseUser, DatabaseUserCredentials};
use cot::common_types::Password;
use cot::form::{Form, FormResult};
use cot::html::Html;
use cot::request::extractors::RequestForm;
use cot::response::{IntoResponse, Redirect, Response};
use cot::db::{Auto, Database, Model, query};
use crate::models::{normalizar_telefone, Medico, Perfil};

// ================= LOGIN =================

// ≈ forms.Form com username e password
#[derive(Form)]
pub struct LoginForm {
    username: String,
    password: Password,
}

// ≈ render(request, "login.html", {"erro": ...})
// Option<String> = "pode ter um texto ou não ter nada" (≈ None do Python)
#[derive(Debug, Template)]
#[template(path = "auth/login.html")]
struct LoginTemplate {
    erro: Option<String>,
    clinica_nome: Option<String>,
}

async fn tela_login(db: &Database, erro: Option<String>) -> cot::Result<Response> {
    let clinica_nome = super::nome_exibicao_clinica(super::clinica_salva(db).await?.as_ref());
    Html::new(LoginTemplate { erro, clinica_nome }.render()?).into_response()
}

// GET /login/ → só mostra a tela
pub async fn login_page(db: Database) -> cot::Result<Response> {
    tela_login(&db, None).await
}

// Validação do login: sem espaços (evita "admin " vs "admin"), só letras ASCII, números, ponto, hífen e underline.
pub fn validar_username(raw: &str) -> Result<String, &'static str> {
    if raw.is_empty() {
        return Err("Preencha o usuário (login).");
    }
    if raw.chars().any(|c| c.is_whitespace()) {
        return Err("O usuário (login) não pode conter espaços.");
    }
    let len = raw.chars().count();
    if !(2..=64).contains(&len) {
        return Err("O usuário (login) deve ter entre 2 e 64 caracteres.");
    }
    if !raw.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) {
        return Err("O usuário (login) só pode ter letras sem acento, números, ponto (.), hífen (-) ou underline (_).");
    }
    Ok(raw.to_ascii_lowercase())
}

// POST /login/ ≈ authenticate() + login() do django.contrib.auth
pub async fn login_submit(auth: Auth, db: Database, RequestForm(form): RequestForm<LoginForm>) -> cot::Result<Response> {
    let dados = match form {
        FormResult::Ok(dados) => dados,
        FormResult::ValidationError(_) => return tela_login(&db, Some("Preencha usuário e senha.".into())).await,
    };

    let username = dados.username.trim().to_ascii_lowercase();
    let credenciais = DatabaseUserCredentials::new(username, dados.password);
    match auth.authenticate(&credenciais).await? {
        Some(usuario) => {
            let nome = usuario.username().unwrap_or_default().to_string();
            let funcoes = super::funcoes_de(&db, &nome).await?;
            if funcoes.is_empty() {
                return tela_login(&db, Some("Este usuário ainda não tem função. Fale com o administrador.".into())).await;
            }
            auth.login(usuario).await?;
            // cada um cai na primeira área que pode abrir (≈ LOGIN_REDIRECT_URL por grupo)
            let salva = super::clinica_salva(&db).await?;
            let cfg = salva.clone().unwrap_or_else(crate::models::Clinica::padrao);
            let chamada_ativa = cfg.chamada_ativa;
            let clinica_nome = super::nome_exibicao_clinica(salva.as_ref());
            let duracao_padrao = cfg.tempo_atendimento_min();
            let dias_atendimento = cfg.dias_ativos_csv();
            Redirect::new(super::Usuario { nome, funcoes, pessoa: None, chamada_ativa, clinica_nome, duracao_padrao, dias_atendimento }.inicio()).into_response()
        }
        None => tela_login(&db, Some("Usuário ou senha inválidos.".into())).await,
    }
}

#[derive(Form)]
pub struct CadastroForm {
    username: String,
    nome: String, // nome da pessoa (vai para o Perfil; o login é o username)
    password: Password,
    confirm_password: Password,
    // funções (checkbox desmarcado não é enviado → None)
    admin: Option<String>,
    gerente: Option<String>,
    recepcionista: Option<String>,
    chamados: Option<String>,
    // checkbox "Médico": marcado = cadastra o médico junto com o login (≈ UserForm + ProfileForm)
    medico: Option<String>,
    crm: Option<String>,
    especialidade: Option<String>,
    telefone: Option<String>,
    telefone2: Option<String>,
    valor_consulta: Option<String>,
}

#[derive(Debug, Template)]
#[template(path = "auth/cadastro.html")]
struct CadastroTemplate {
    erro: Option<String>,
    clinica_nome: Option<String>,
}

async fn tela_cadastro(db: &Database, erro: Option<String>) -> cot::Result<Response> {
    let clinica_nome = super::nome_exibicao_clinica(super::clinica_salva(db).await?.as_ref());
    Html::new(CadastroTemplate { erro, clinica_nome }.render()?).into_response()
}

// GET /cadastro/: só o Admin cria contas novas
pub async fn cadastro_page(auth: Auth, db: Database) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::CONFIGURACOES) {
        return super::negado(&u);
    }
    tela_cadastro(&db, None).await
}

// POST /cadastro/ ≈ User.objects.create_user(username, password)
pub async fn cadastro_submit(auth: Auth, db: Database, RequestForm(form): RequestForm<CadastroForm>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::CONFIGURACOES) {
        return super::negado(&u);
    }
    let dados = match form {
        FormResult::Ok(dados) => dados,
        FormResult::ValidationError(_) => return tela_cadastro(&db, Some("Preencha todos os campos.".into())).await,
       
    };

    // ≈ clean() do Django: validações antes de salvar
    let username = match validar_username(&dados.username) {
        Ok(u) => u,
        Err(msg) => return tela_cadastro(&db, Some(msg.into())).await,
    };
    if dados.password.as_str().chars().count() < 8 {
        return tela_cadastro(&db, Some("A senha precisa ter pelo menos 8 caracteres.".into())).await;
    }
    if dados.password.as_str() != dados.confirm_password.as_str() {
        return tela_cadastro(&db, Some("As senhas não conferem.".into())).await;
    }
    if DatabaseUser::get_by_username(&db, &username).await?.is_some() {
        return tela_cadastro(&db, Some("Esse usuário já existe.".into())).await;
    }

    // ≈ ProfileForm.is_valid(): com "Médico" marcado, os dados do médico são obrigatórios
    let novo_medico = if dados.medico.is_some() {
        let (Some(crm), Some(especialidade), Some(telefone)) = (dados.crm, dados.especialidade, dados.telefone) else {
            return tela_cadastro(&db, Some("Médico: preencha CRM, especialidade e telefone.".into())).await;
        };
        let telefone = normalizar_telefone(&telefone);
        if telefone.is_empty() {
            return tela_cadastro(&db, Some("Médico: preencha o telefone.".into())).await;
        }
        let telefone2 = dados.telefone2.map(|t| normalizar_telefone(&t)).filter(|t| !t.is_empty());
        let valor_consulta_centavos = match dados
            .valor_consulta
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(crate::models::parse_valor_reais)
            .transpose()
        {
            Ok(v) => v,
            Err(msg) => return tela_cadastro(&db, Some(msg.into())).await,
        };
        // ≈ clean_crm(): CRM é unique, então avisa antes de o banco recusar
        if query!(Medico, $crm == crm.clone()).get(&db).await?.is_some() {
            return tela_cadastro(&db, Some(format!("Já existe um médico com o CRM {crm}."))).await;
        }
        Some(Medico {
            id: Auto::auto(),
            codigo: uuid::Uuid::new_v4().to_string(), // ≈ default=uuid.uuid4
            nome: dados.nome.clone(),
            telefone,
            telefone2,
            especialidade,
            crm,
            usuario: None, // gravar_funcoes liga ao login
            valor_consulta_centavos,
            cor: None, // escolhida depois em Médicos
        })
    } else {
        None
    };

    // funções antes do usuário: se a escolha for inválida, nada é criado
    let escolhidas = super::controle::marcadas(&dados.admin, &dados.gerente, &dados.recepcionista, &dados.chamados);
    if let Err(erro) = super::controle::gravar_funcoes(&db, &username, escolhidas, novo_medico).await? {
        return tela_cadastro(&db, Some(erro)).await;
    }
    Perfil { id: Auto::auto(), codigo: uuid::Uuid::new_v4().to_string(), usuario: username.clone(), nome: dados.nome }
        .save(&db)
        .await?;
    DatabaseUser::create_user(&db, username, dados.password).await?;

    // quem cria a conta já está logado: volta para as Configurações
    Redirect::new("/controle/").into_response()
}

// GET /sair/ ≈ django.contrib.auth.logout(request) + redirect("/")
pub async fn sair(auth: Auth) -> cot::Result<Response> {
    auth.logout().await?;
    Redirect::new("/").into_response()
}
// ================= MINHA SENHA =================
// ≈ PasswordChangeView do Django: qualquer pessoa logada troca a própria senha.
// O form fica num modal do base_painel.html; a resposta volta para a página de onde veio
// com ?senha=<código>, e o JS de lá mostra o aviso (e reabre o modal se deu erro).

#[derive(Form)]
pub struct SenhaForm {
    senha_atual: Password,
    senha: Password,
    confirmar_senha: Password,
    voltar: Option<String>, // location.pathname da página que abriu o modal
}

fn volta(u: &super::Usuario, voltar: Option<String>, codigo: &str) -> cot::Result<Response> {
    // só caminho interno: evita redirecionar para outro site (//site.com)
    let caminho = voltar.filter(|v| v.starts_with('/') && !v.starts_with("//") && !v.contains(['?', '\\']));
    Redirect::new(format!("{}?senha={codigo}", caminho.as_deref().unwrap_or(u.inicio()))).into_response()
}

// GET /senha/: não há página; manda para a área da pessoa (o modal abre pelo menu)
pub async fn senha_page(auth: Auth, db: Database) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?;
    super::negado(&u)
}

// POST /senha/
pub async fn senha_submit(auth: Auth, db: Database, RequestForm(form): RequestForm<SenhaForm>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?;
    if u.funcoes.is_empty() {
        return super::negado(&u); // sem login → /sair/
    }
    let FormResult::Ok(dados) = form else {
        return volta(&u, None, "vazio");
    };
    let voltar = dados.voltar;
    // confere a senha atual (≈ user.check_password): quem achar a tela aberta não troca sem saber a senha
    let credenciais = DatabaseUserCredentials::new(u.nome.clone(), dados.senha_atual);
    let Some(mut conta) = DatabaseUser::authenticate(&db, &credenciais).await? else {
        return volta(&u, voltar, "atual");
    };
    if dados.senha.as_str().chars().count() < 8 {
        return volta(&u, voltar, "curta");
    }
    if dados.senha.as_str() != dados.confirmar_senha.as_str() {
        return volta(&u, voltar, "difere");
    }
    conta.set_password(&dados.senha);
    conta.save(&db).await?;
    // ≈ update_session_auth_hash: sem isto a sessão fica inválida e a pessoa é deslogada
    auth.login(Box::new(conta)).await?;
    volta(&u, voltar, "trocada")
}
