use cot::Template;
use cot::html::Html;
use cot::request::extractors::StaticFiles;

#[derive(Debug, Template)]
#[template(path = "paciente/painel.html")]
struct PacienteTemplate {
    static_files: StaticFiles,
}

// GET /paciente/
pub async fn painel(static_files: StaticFiles) -> cot::Result<Html> {
    let template = PacienteTemplate { static_files };
    Ok(Html::new(template.render()?))
}
