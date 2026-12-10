use cot::db::{model, Auto}; // importar o banco

#[model]
pub struct Usuario {
    #[model(primary_key)] // o campo id é gerado automaticamente pelo banco
    pub id: Auto<i64>,
    pub nome: String,
    pub email: String,
    pub idade: i32,
}