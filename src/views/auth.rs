use cot::Template;
use cot::auth::Auth;
use cot::auth::db::{DatabaseUser, DatabaseUserCredentials};
use cot::common_types::Password;
use cot::form::{Form, FormResult};
use cot::html::Html;
use cot::request::extractors::RequestForm;
use cot::response::{IntoResponse, Redirect, Response};
use cot::db::Database;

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
}

fn tela_login(erro: Option<String>) -> cot::Result<Response> {
    Html::new(LoginTemplate { erro }.render()?).into_response()
}

// GET /login/ → só mostra a tela
pub async fn login_page() -> cot::Result<Response> {
    tela_login(None)
}

// POST /login/ ≈ authenticate() + login() do django.contrib.auth
pub async fn login_submit(auth: Auth, RequestForm(form): RequestForm<LoginForm>) -> cot::Result<Response> {
    let dados = match form {
        FormResult::Ok(dados) => dados,
        FormResult::ValidationError(_) => return tela_login(Some("Preencha usuário e senha.".into())),
    };

    let credenciais = DatabaseUserCredentials::new(dados.username, dados.password);
    match auth.authenticate(&credenciais).await? {
        Some(usuario) => {
            auth.login(usuario).await?;
            Redirect::new("/gestao/").into_response() // ≈ redirect("/gestao/")
        }
        None => tela_login(Some("Usuário ou senha inválidos.".into())),
    }
}

#[derive(Form)]
pub struct CadastroForm {
    username: String,
    password: Password,
    confirm_password: Password,
}

#[derive(Debug, Template)]
#[template(path = "auth/cadastro.html")]
struct CadastroTemplate {
    erro: Option<String>,
}

fn tela_cadastro(erro: Option<String>) -> cot::Result<Response> {
    Html::new(CadastroTemplate { erro }.render()?).into_response()
}

// GET /cadastro/: só quem já está logado cria contas novas
pub async fn cadastro_page(auth: Auth) -> cot::Result<Response> {
    if !auth.user().is_authenticated() {          // ≈ @login_required
        return Redirect::new("/").into_response();
    }
    tela_cadastro(None)
}

// POST /cadastro/ ≈ User.objects.create_user(username, password)
pub async fn cadastro_submit(auth: Auth, db: Database, RequestForm(form): RequestForm<CadastroForm>) -> cot::Result<Response> {
    if !auth.user().is_authenticated() {          // ≈ @login_required
        return Redirect::new("/").into_response();
    }
    let dados = match form {
        FormResult::Ok(dados) => dados,
        FormResult::ValidationError(_) => return tela_cadastro(Some("Preencha todos os campos.".into())),
       
    };

    // ≈ clean() do Django: validações antes de salvar
    if dados.password.as_str().chars().count() < 8 {
        return tela_cadastro(Some("A senha precisa ter pelo menos 8 caracteres.".into()));
    }
    if dados.password.as_str() != dados.confirm_password.as_str() {
        return tela_cadastro(Some("As senhas não conferem.".into()));
    }
    if DatabaseUser::get_by_username(&db, &dados.username).await?.is_some() {
        return tela_cadastro(Some("Esse usuário já existe.".into()));
    }

    DatabaseUser::create_user(&db, dados.username, dados.password).await?;

    // quem cria a conta já está logado: volta para as Configurações
    Redirect::new("/controle/").into_response()
}

// GET /sair/ ≈ django.contrib.auth.logout(request) + redirect("/")
pub async fn sair(auth: Auth) -> cot::Result<Response> {
    auth.logout().await?;
    Redirect::new("/").into_response()
}