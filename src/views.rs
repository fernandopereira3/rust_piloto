use cot::auth::Auth;
pub mod auth;
pub mod controle;
pub mod gestao;
pub mod medico;
pub mod paciente;


pub fn usuario(auth: &Auth) -> String {
    auth.user().username().unwrap_or_default().to_string()
}