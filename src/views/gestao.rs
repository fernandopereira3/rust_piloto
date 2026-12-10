use cot::Template;
use cot::html::Html;
use cot::request::extractors::StaticFiles;

#[derive(Debug, Template)]
#[template(path = "gestao/painel.html")]
struct GestaoTemplate {
    static_files: StaticFiles,
}

// GET /gestao/
pub async fn painel(static_files: StaticFiles) -> cot::Result<Html> {
    let template = GestaoTemplate { static_files };
    Ok(Html::new(template.render()?))
}
