use cot::Template;
use cot::html::Html;
use cot::request::extractors::StaticFiles;

#[derive(Debug, Template)]
#[template(path = "medico/painel.html")]
struct MedicoTemplate {
    static_files: StaticFiles,
}

// GET /medico/
pub async fn painel(static_files: StaticFiles) -> cot::Result<Html> {
    let template = MedicoTemplate { static_files };
    Ok(Html::new(template.render()?))
}
