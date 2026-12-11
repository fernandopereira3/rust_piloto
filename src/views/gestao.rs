use cot::Template;
use cot::auth::Auth;
use cot::html::Html;
use cot::db::{Auto, Database, Model, query};
use cot::form::{Form, FormResult};
use cot::request::extractors::RequestForm;
use cot::response::{IntoResponse, Redirect, Response};
use crate::models::Paciente;

#[derive(Debug, Template)]
#[template(path = "gestao/painel.html")]
struct GestaoTemplate { usuario: String }

// GET /gestao/
pub async fn painel(auth: Auth) -> cot::Result<Response> {
    if !auth.user().is_authenticated() {          // ≈ @login_required
        return Redirect::new("/").into_response();
    }
    Html::new(GestaoTemplate { usuario: super::usuario(&auth) }.render()?).into_response()
}

#[derive(Form)]
pub struct PacienteForm {
    pub nome: String,
    pub nascimento: Option<chrono::NaiveDate>,
    pub telefone: String,
    pub convenio: Option<String>,
    pub email: Option<String>,
    pub cpf: Option<String>,
}

#[derive(Template)]
#[template(path = "gestao/pacientes.html")]
struct PacientesTemplate {
    pacientes: Vec<Paciente>,
    erro: Option<String>,
    usuario: String,
}

// monta a tela (usada pelo GET e pelo POST com erro)
async fn tela_pacientes(auth: &Auth, db: &Database, erro: Option<String>) -> cot::Result<Response> {
    let pacientes = Paciente::objects().all(db).await?;
    Html::new(PacientesTemplate { pacientes, erro, usuario: super::usuario(auth) }.render()?).into_response()
}

// GET /gestao/pacientes/
pub async fn pacientes_page(auth: Auth, db: Database) -> cot::Result<Response> {
    if !auth.user().is_authenticated() {          // ≈ @login_required
        return Redirect::new("/").into_response();
    }
    tela_pacientes(&auth, &db, None).await
}

// POST /gestao/pacientes/
pub async fn pacientes_submit(auth: Auth, db: Database, RequestForm(form): RequestForm<PacienteForm>) -> cot::Result<Response> {
    if !auth.user().is_authenticated() {          // ≈ @login_required
        return Redirect::new("/").into_response();
    }
    let dados = match form {
        FormResult::Ok(dados) => dados,
        FormResult::ValidationError(_) => return tela_pacientes(&auth, &db, Some("Preencha nome e telefone.".into())).await,
    };

    // ≈ clean_cpf(): CPF é unique, então avisa antes de o banco recusar
    if dados.cpf.is_some() && query!(Paciente, $cpf == dados.cpf.clone()).get(&db).await?.is_some() {
        return tela_pacientes(&auth, &db, Some("Já existe um paciente com esse CPF.".into())).await;
    }

    let mut paciente = Paciente {
        id: Auto::auto(),
        nome: dados.nome,
        nascimento: dados.nascimento,
        telefone: dados.telefone,
        convenio: dados.convenio,
        email: dados.email,
        cpf: dados.cpf,
    };
    paciente.save(&db).await?;

    // ≈ return redirect(...): evita cadastrar de novo se apertar F5
    Redirect::new("/gestao/pacientes/").into_response()
}