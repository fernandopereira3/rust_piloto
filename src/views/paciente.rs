use cot::Template;
use cot::html::Html;

#[derive(Debug, Template)]
#[template(path = "paciente/painel.html")]
struct PacienteTemplate;

// GET /paciente/
pub async fn painel() -> cot::Result<Html> {
    let template = PacienteTemplate;
    Ok(Html::new(template.render()?))
}
