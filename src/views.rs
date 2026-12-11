pub mod auth;
pub mod controle;
pub mod gestao;
pub mod medico;
pub mod paciente;
use cot::db::{Auto, Database, Model, query};
use cot::form::{Form, FormResult};
use cot::html::{Html, HtmlTag};
use cot::request::extractors::RequestForm;
use crate::models::Usuario;

// Os nomes dos campos precisam ser iguais aos name="..." do <form> no HTML
#[derive(Form)]
pub struct UsuarioForm {
    nome: String,
    email: String,
    idade: i32,
}

pub async fn usuarios(db: Database, RequestForm(form): RequestForm<UsuarioForm>) -> cot::Result<Html> {
    // o cot lê o corpo do POST e tenta converter para UsuarioForm
    let dados = match form {
        FormResult::Ok(dados) => dados,
        FormResult::ValidationError(_) => {
            return Ok(Html::new("Dados inválidos. <a href=\"/\">Voltar</a>"));
        }
    };

    // SELECT ... WHERE email = ?  → se achou alguém, o usuário já existe
    let existente = query!(Usuario, $email == dados.email.clone()).get(&db).await?;
    if existente.is_some() {
        return Ok(mensagem(format!("Já existe um usuário com o e-mail {}.", dados.email)));
    }

    let mut u = Usuario {
        id: Auto::auto(),
        nome: dados.nome,
        email: dados.email,
        idade: dados.idade,
    };

    u.save(&db).await?;

    Ok(mensagem(format!("Usuário {} salvo!", u.nome)))
}

// Monta a resposta escapando o texto: se alguém digitar <script> no nome,
// aparece como texto em vez de rodar no navegador
fn mensagem(texto: String) -> Html {
    let mut p = HtmlTag::new("p");
    p.push_str(texto);
    Html::new(format!("{} <a href=\"/\">Voltar</a>", p.render().as_str()))
}
