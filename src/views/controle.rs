use cot::Template;
use cot::auth::Auth;
use cot::db::{Auto, Database, Model, query};
use cot::form::{Form, FormResult};
use cot::html::Html;
use cot::request::extractors::RequestForm;
use cot::response::{IntoResponse, Redirect, Response};
use crate::models::Medico;

#[derive(Debug, Template)]
#[template(path = "controle/painel.html")]
struct ControleTemplate { usuario: String }

// GET /controle/
pub async fn painel(auth: Auth) -> cot::Result<Response> {
    if !auth.user().is_authenticated() {          // ≈ @login_required
        return Redirect::new("/").into_response();
    }
    Html::new(ControleTemplate { usuario: super::usuario(&auth) }.render()?).into_response()
}

// ================= MÉDICOS =================
// Mesmo padrão de /gestao/pacientes/ (veja src/views/gestao.rs)

// ≈ forms.Form; os nomes batem com os name="..." do HTML
#[derive(Form)]
pub struct MedicoForm {
    nome: String,
    telefone: String,
    telefone2: Option<String>, // campo vazio no form vira None
    especialidade: String,
    crm: String,
}

#[derive(Template)]
#[template(path = "controle/medicos.html")]
struct MedicosTemplate {
    medicos: Vec<Medico>, // ≈ {"medicos": Medico.objects.all()}
    erro: Option<String>,
    usuario: String,
}

// monta a tela (usada pelo GET e pelo POST com erro)
async fn tela_medicos(auth: &Auth, db: &Database, erro: Option<String>) -> cot::Result<Response> {
    let medicos = Medico::objects().all(db).await?;
    Html::new(MedicosTemplate { medicos, erro, usuario: super::usuario(auth) }.render()?).into_response()
}

// GET /controle/medicos/
pub async fn medicos_page(auth: Auth, db: Database) -> cot::Result<Response> {
    if !auth.user().is_authenticated() {          // ≈ @login_required
        return Redirect::new("/").into_response();
    }
    tela_medicos(&auth, &db, None).await
}

// POST /controle/medicos/
pub async fn medicos_submit(auth: Auth, db: Database, RequestForm(form): RequestForm<MedicoForm>) -> cot::Result<Response> {
    if !auth.user().is_authenticated() {          // ≈ @login_required
        return Redirect::new("/").into_response();
    }
    let dados = match form {
        FormResult::Ok(dados) => dados,
        FormResult::ValidationError(_) => {
            return tela_medicos(&auth, &db, Some("Preencha nome, telefone, especialidade e CRM.".into())).await;
        }
    };

    // ≈ clean_crm(): CRM é unique, então avisa antes de o banco recusar.
    // Aqui o crm é String (obrigatório), não Option: dá para comparar direto.
    if query!(Medico, $crm == dados.crm.clone()).get(&db).await?.is_some() {
        return tela_medicos(&auth, &db, Some(format!("Já existe um médico com o CRM {}.", dados.crm))).await;
    }

    let mut medico = Medico {
        id: Auto::auto(),
        codigo: uuid::Uuid::new_v4().to_string(), // ≈ default=uuid.uuid4
        nome: dados.nome,
        telefone: dados.telefone,
        telefone2: dados.telefone2,
        especialidade: dados.especialidade,
        crm: dados.crm,
    };
    medico.save(&db).await?;

    // ≈ return redirect(...): evita cadastrar de novo se apertar F5
    Redirect::new("/controle/medicos/").into_response()
}
