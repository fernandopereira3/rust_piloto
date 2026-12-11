use cot::Template;
use cot::auth::Auth;
use cot::html::Html;
use cot::response::{IntoResponse, Redirect, Response};

#[derive(Debug, Template)]
#[template(path = "medico/painel.html")]
struct MedicoTemplate;

// GET /medico/
pub async fn painel(auth: Auth) -> cot::Result<Response> {
    if !auth.user().is_authenticated() {          // ≈ @login_required
        return Redirect::new("/").into_response();
    }
    Html::new(MedicoTemplate.render()?).into_response()
}
