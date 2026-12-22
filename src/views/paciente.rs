use cot::Template;
use cot::db::Database;
use cot::html::Html;

#[derive(Debug, Template)]
#[template(path = "paciente/painel.html")]
struct PacienteTemplate {
    clinica_nome: Option<String>,
}

// GET /paciente/
pub async fn painel(db: Database) -> cot::Result<Html> {
    let clinica_nome = super::nome_exibicao_clinica(super::clinica_salva(&db).await?.as_ref());
    let template = PacienteTemplate { clinica_nome };
    Ok(Html::new(template.render()?))
}
