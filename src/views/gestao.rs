use cot::Template;
use cot::auth::Auth;
use cot::html::Html;
use cot::db::{Auto, Database, Model, query};
use cot::form::{Form, FormResult};
use cot::request::extractors::RequestForm;
use cot::response::{IntoResponse, Redirect, Response};
use crate::models::Paciente;
use cot::error::NotFound;
use cot::request::extractors::Path;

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

#[derive(Template)]
#[template(path = "gestao/paciente_editar.html")]
struct EditarPacienteTemplate {
    paciente: Paciente,
    erro: Option<String>,
    usuario: String,
}

pub async fn editar_paciente(auth: Auth, db: Database, Path(id): Path<i64>) -> cot::Result<Response> {
    // = @login_required do django
    if !auth.user().is_authenticated() {          // ≈ @login_required
        return Redirect::new("/").into_response();
    }
    let Some(paciente) = query!(Paciente, $id == id).get(&db).await? else {
        return Err(NotFound::with_message("Paciente não encontrado").into());    };
    tela_editar(&auth, paciente, None)}

// monta a tela de edição (usada pelo GET e pelo POST com erro)
fn tela_editar(auth: &Auth, paciente: Paciente, erro: Option<String>) -> cot::Result<Response> {
    Html::new(EditarPacienteTemplate { paciente, erro, usuario: super::usuario(auth) }.render()?).into_response()
}

// POST /gestao/pacientes/{id}/
pub async fn editar_submit(auth: Auth, db: Database, Path(id): Path<i64>, RequestForm(form): RequestForm<PacienteForm>) -> cot::Result<Response> {
    if !auth.user().is_authenticated() {          // ≈ @login_required
        return Redirect::new("/").into_response();
    }
    let Some(mut paciente) = query!(Paciente, $id == id).get(&db).await? else {
        return Err(NotFound::with_message("Paciente não encontrado").into());
    };
    let dados = match form {
        FormResult::Ok(dados) => dados,
        FormResult::ValidationError(_) => return tela_editar(&auth, paciente, Some("Preencha nome e telefone.".into())),
    };

    // ≈ Paciente.objects.filter(cpf=cpf).exclude(pk=id).exists()
    if dados.cpf.is_some() && query!(Paciente, $cpf == dados.cpf.clone() && $id != id).get(&db).await?.is_some() {
        return tela_editar(&auth, paciente, Some("Já existe outro paciente com esse CPF.".into()));
    }

    paciente.nome = dados.nome;
    paciente.nascimento = dados.nascimento;
    paciente.telefone = dados.telefone;
    paciente.convenio = dados.convenio;
    paciente.email = dados.email;
    paciente.cpf = dados.cpf;
    paciente.save(&db).await?; // já tem id: atualiza em vez de criar

    Redirect::new("/gestao/pacientes/").into_response()
}
