use cot::db::{model, Auto}; // importar o banco

#[model]
pub struct Paciente {
    #[model(primary_key)] // o campo id é gerado automaticamente pelo banco
    pub id: Auto<i64>,
    pub nome: String,
    pub nascimento: Option<chrono::NaiveDate>,
    pub telefone: String,
    pub convenio: Option<String>,
    pub email: Option<String>,
    #[model(unique)] // o campo cpf é único no banco
    pub cpf: Option<String>,
}

#[model]
pub struct Medico {
    #[model(primary_key)] // o campo id é gerado automaticamente pelo banco
    pub id: Auto<i64>,
    pub nome: String,
    pub telefone: String,
    pub telefone2: Option<String>,
    pub especialidade: String, // campo especialidade é obrigatorio
    #[model(unique)]
    pub crm: String,
}

