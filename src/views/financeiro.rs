use cot::Template;
use cot::auth::Auth;
use cot::db::Database;
use cot::html::Html;
use cot::response::{IntoResponse, Response};

#[derive(Template)]
#[template(path = "financeiro/painel.html")]
struct FinanceiroTemplate { usuario: super::Usuario }

// GET /financeiro/  (por enquanto só a tela; os models do financeiro vêm depois)
pub async fn painel(auth: Auth, db: Database) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::FINANCEIRO) {
        return super::negado(&u);
    }
    Html::new(FinanceiroTemplate { usuario: u }.render()?).into_response()
}
