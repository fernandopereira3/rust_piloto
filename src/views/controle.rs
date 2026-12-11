use cot::Template;
use cot::html::Html;
use cot::request::extractors::StaticFiles;

#[derive(Debug, Template)]
#[template(path = "controle/painel.html")]
struct ControleTemplate {
    static_files: StaticFiles,
}

// GET /controle/
pub async fn painel(static_files: StaticFiles) -> cot::Result<Html> {
    let template = ControleTemplate { static_files };
    Ok(Html::new(template.render()?))
}
